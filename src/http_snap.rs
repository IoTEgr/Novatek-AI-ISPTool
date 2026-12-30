use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::image_ops::{compute_metrics, save_png, RgbImage, SnapReport};

pub const DEFAULT_WEB_PORT: u16 = 80;
pub const DEFAULT_WEB_SNAP_PATH: &str = "/action/snap?cam=0&stream=0";

#[derive(Debug, Clone)]
pub struct ParsedUrl {
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
    pub user: Option<String>,
    pub pass: Option<String>,
}

pub fn parse_http_url(url: &str) -> Result<ParsedUrl> {
    let rest = url
        .strip_prefix("http://")
        .with_context(|| format!("仅支持 http:// 抓图 URL（收到: {}）", url))?;
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
        None => (None, authority),
    };
    let (user, pass) = match userinfo {
        Some(u) => match u.split_once(':') {
            Some((usr, pwd)) => (Some(usr.to_string()), Some(pwd.to_string())),
            None => (Some(u.to_string()), Some(String::new())),
        },
        None => (None, None),
    };
    let (host, port) = if hostport.starts_with('[') {
        let end = hostport.find(']').context("IPv6 URL 格式错误")?;
        let h = hostport[..=end].to_string();
        let after = &hostport[end + 1..];
        let p = if let Some(ps) = after.strip_prefix(':') {
            ps.parse::<u16>().context("端口非法")?
        } else {
            80
        };
        (h, p)
    } else if let Some((h, ps)) = hostport.rsplit_once(':') {
        (h.to_string(), ps.parse::<u16>().context("端口非法")?)
    } else {
        (hostport.to_string(), 80)
    };
    if host.is_empty() {
        bail!("URL 缺少主机名: {}", url);
    }
    Ok(ParsedUrl {
        host,
        port,
        path_and_query,
        user,
        pass,
    })
}

pub fn build_snap_url(ip: &str, port: u16, path: &str) -> String {
    let p = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    };
    if port == 80 {
        format!("http://{}{}", ip, p)
    } else {
        format!("http://{}:{}{}", ip, port, p)
    }
}

struct HttpResponse {
    status: u16,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

fn decode_chunked(mut data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let Some(pos) = data.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let line = std::str::from_utf8(&data[..pos]).context("chunk 大小行非 UTF-8")?;
        let hex = line.split(';').next().unwrap_or("").trim();
        let sz = usize::from_str_radix(hex, 16)
            .with_context(|| format!("chunk 大小解析失败: '{}'", hex))?;
        data = &data[pos + 2..];
        if sz == 0 {
            break;
        }
        if data.len() < sz {
            bail!("chunked 响应体截断: 需要 {}, 实际 {}", sz, data.len());
        }
        out.extend_from_slice(&data[..sz]);
        data = &data[sz..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}

fn http_get(
    url: &ParsedUrl,
    auth_header: Option<&str>,
    timeout_ms: u64,
) -> Result<HttpResponse> {
    let addr_str = format!("{}:{}", url.host, url.port);
    let addr = addr_str
        .to_socket_addrs()
        .with_context(|| format!("无法解析 HTTP 地址 {}", addr_str))?
        .next()
        .with_context(|| format!("未解析到 HTTP 地址 {}", addr_str))?;
    let timeout = Duration::from_millis(timeout_ms);
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .with_context(|| format!("无法连接设备网页端 {}", addr_str))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let host_hdr = if url.port == 80 {
        url.host.clone()
    } else {
        format!("{}:{}", url.host, url.port)
    };
    let mut req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Novatek-AI-ISPTool/0.1\r\nAccept: image/jpeg,image/png,*/*\r\nConnection: close\r\n",
        url.path_and_query, host_hdr
    );
    if let Some(auth) = auth_header {
        req.push_str(&format!("Authorization: {}\r\n", auth));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).context("发送 HTTP 请求失败")?;

    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > 32 * 1024 * 1024 {
                    bail!("HTTP 响应超过 32 MB 限制");
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                if !raw.is_empty() {
                    break;
                }
                return Err(e.into());
            }
            Err(e) => return Err(e.into()),
        }
    }

    let hdr_end = find_header_end(&raw).context("HTTP 响应缺少头部结束符")?;
    let hdr_str = String::from_utf8_lossy(&raw[..hdr_end]);
    let mut lines = hdr_str.split("\r\n").filter(|l| !l.is_empty());
    let status_line = lines.next().context("HTTP 响应缺少状态行")?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .context("HTTP 状态行格式错误")?
        .parse()
        .context("HTTP 状态码非数字")?;

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let raw_body = &raw[hdr_end..];
    let body = if headers
        .get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false)
    {
        decode_chunked(raw_body)?
    } else if let Some(cl) = headers.get("content-length").and_then(|v| v.parse::<usize>().ok()) {
        if raw_body.len() < cl {
            bail!("HTTP 响应体不完整: 收到 {}, 预期 {}", raw_body.len(), cl);
        }
        raw_body[..cl].to_vec()
    } else {
        raw_body.to_vec()
    };

    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

fn parse_auth_params(challenge: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let s = challenge.trim();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b',') {
            i += 1;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b' ' && bytes[i] != b',' {
            i += 1;
        }
        let key = s[k_start..i].trim().to_ascii_lowercase();
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let mut v = String::new();
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                }
                v.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            v
        } else {
            let v_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            s[v_start..i].trim().to_string()
        };
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn build_digest_header(
    user: &str,
    pass: &str,
    method: &str,
    uri: &str,
    www_auth: &str,
) -> Result<String> {
    let params_str = www_auth
        .trim()
        .strip_prefix("Digest ")
        .or_else(|| www_auth.trim().strip_prefix("digest "))
        .context("非 Digest 认证质询")?;
    let p = parse_auth_params(params_str);
    let realm = p.get("realm").map(String::as_str).unwrap_or("");
    let nonce = p.get("nonce").context("Digest 质询缺少 nonce")?;
    let opaque = p.get("opaque").map(String::as_str);
    let qop_raw = p.get("qop").map(String::as_str).unwrap_or("");
    let use_qop_auth = qop_raw.split(',').any(|q| q.trim().eq_ignore_ascii_case("auth"));

    let ha1 = md5_hex(format!("{}:{}:{}", user, realm, pass).as_bytes());
    let ha2 = md5_hex(format!("{}:{}", method, uri).as_bytes());

    let mut header = if use_qop_auth {
        let nc = "00000001";
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let cnonce = format!("{:08x}", nanos ^ 0x5a3c_9e11);
        let response = md5_hex(format!("{}:{}:{}:{}:auth:{}", ha1, nonce, nc, cnonce, ha2).as_bytes());
        format!(
            "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", qop=auth, nc={}, cnonce=\"{}\", response=\"{}\"",
            user, realm, nonce, uri, nc, cnonce, response
        )
    } else {
        let response = md5_hex(format!("{}:{}:{}", ha1, nonce, ha2).as_bytes());
        format!(
            "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", response=\"{}\"",
            user, realm, nonce, uri, response
        )
    };
    if let Some(op) = opaque {
        header.push_str(&format!(", opaque=\"{}\"", op));
    }
    if let Some(alg) = p.get("algorithm") {
        header.push_str(&format!(", algorithm={}", alg));
    }
    Ok(header)
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

// Pure-Rust RFC 1321 MD5 for HTTP Digest Auth (zero extra crate dependency)
fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{:02x}", byte));
        }
    }
    out
}

fn decode_image_bytes(bytes: &[u8]) -> Result<(RgbImage, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut decoder = zune_jpeg::JpegDecoder::new(bytes);
        let pixels = decoder
            .decode()
            .map_err(|e| anyhow::anyhow!("JPEG 解码失败: {:?}", e))?;
        let info = decoder.info().context("读取 JPEG 尺寸信息失败")?;
        let w = info.width as u32;
        let h = info.height as u32;
        let expected_rgb = (w * h * 3) as usize;
        let data = if pixels.len() == expected_rgb {
            pixels
        } else if pixels.len() == (w * h) as usize {
            let mut rgb = Vec::with_capacity(expected_rgb);
            for g in pixels {
                rgb.extend_from_slice(&[g, g, g]);
            }
            rgb
        } else {
            bail!(
                "不支持的 JPEG 色彩分量长度: len={}, w={}, h={}",
                pixels.len(),
                w,
                h
            );
        };
        Ok((RgbImage { width: w, height: h, data }, "JPEG_FROM_HTTP"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let decoder = png::Decoder::new(Cursor::new(bytes));
        let mut reader = decoder.read_info()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        let raw = &buf[..info.buffer_size()];
        let data = match info.color_type {
            png::ColorType::Rgb => raw.to_vec(),
            png::ColorType::Rgba => raw.chunks_exact(4).flat_map(|c| &c[..3]).copied().collect(),
            png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g]).collect(),
            other => bail!("不支持的 PNG 颜色类型: {:?}", other),
        };
        Ok((
            RgbImage {
                width: info.width,
                height: info.height,
                data,
            },
            "PNG_FROM_HTTP",
        ))
    } else {
        let preview = String::from_utf8_lossy(&bytes[..bytes.len().min(120)]);
        bail!("网页抓图返回非 JPEG/PNG 内容 (len={}): {}", bytes.len(), preview);
    }
}

pub fn snap_from_http(
    url_str: &str,
    user_opt: Option<&str>,
    pass_opt: Option<&str>,
    out_path: &Path,
    timeout_ms: u64,
) -> Result<SnapReport> {
    let url = parse_http_url(url_str)?;
    let user = user_opt.or(url.user.as_deref());
    let pass = pass_opt.or(url.pass.as_deref()).unwrap_or("");

    let mut resp = http_get(&url, None, timeout_ms)?;
    if resp.status == 401 {
        let Some(u) = user else {
            bail!(
                "网页抓图需要认证 (HTTP 401)，请传入 --web-user <用户名> --web-pass <密码> 或在 --snap-url 中附带账密，URL={}",
                url_str
            );
        };
        let www_auth = resp
            .headers
            .get("www-authenticate")
            .map(String::as_str)
            .unwrap_or("");
        let auth_hdr = if www_auth.to_ascii_lowercase().starts_with("digest ") {
            build_digest_header(u, pass, "GET", &url.path_and_query, www_auth)?
        } else {
            format!("Basic {}", base64_encode(format!("{}:{}", u, pass).as_bytes()))
        };
        resp = http_get(&url, Some(&auth_hdr), timeout_ms)?;
    }

    if resp.status != 200 {
        bail!(
            "网页抓图失败: HTTP {} (URL={})",
            resp.status,
            url_str
        );
    }

    let (rgb, _fmt_name) = decode_image_bytes(&resp.body)?;
    save_png(&rgb, out_path)?;
    let metrics = compute_metrics(&rgb);

    Ok(SnapReport {
        source: "web_http_snap".to_string(),
        output: out_path.display().to_string(),
        metrics,
        burst: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn parse_url_with_userinfo_and_port() {
        let u = parse_http_url("http://admin:123456@192.168.1.25:8080/action/snap?cam=0&stream=0").unwrap();
        assert_eq!(u.host, "192.168.1.25");
        assert_eq!(u.port, 8080);
        assert_eq!(u.path_and_query, "/action/snap?cam=0&stream=0");
        assert_eq!(u.user.as_deref(), Some("admin"));
        assert_eq!(u.pass.as_deref(), Some("123456"));
    }

    #[test]
    fn http_digest_auth_and_png_snap_end_to_end() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        // Build a tiny valid 8x8 RGB PNG payload
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 8, 8);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let pixels = vec![120u8; 8 * 8 * 3];
            w.write_image_data(&pixels).unwrap();
        }

        let handle = std::thread::spawn(move || {
            let realm = "IPCAM";
            let nonce = "abc123nonce";
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.to_ascii_lowercase().contains("authorization: digest ") {
                    let hdr = format!(
                        "HTTP/1.0 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
                        png_bytes.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(&png_bytes).unwrap();
                } else {
                    let hdr = format!(
                        "HTTP/1.0 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"{}\", qop=\"auth\", nonce=\"{}\", opaque=\"op123\", algorithm=\"MD5\", stale=\"FALSE\"\r\nContent-Length: 0\r\n\r\n",
                        realm, nonce
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                }
            }
        });

        let out = std::env::temp_dir().join(format!("novatek_ai_http_snap_{}.png", port));
        let url = build_snap_url("127.0.0.1", port, DEFAULT_WEB_SNAP_PATH);
        let rep = snap_from_http(&url, Some("admin"), Some("123456"), &out, 3000).unwrap();
        handle.join().unwrap();

        assert_eq!(rep.source, "web_http_snap");
        assert_eq!(rep.metrics.width, 8);
        assert!((rep.metrics.mean_luma - 120.0).abs() < 1.0);
        let _ = std::fs::remove_file(&out);
    }
}
