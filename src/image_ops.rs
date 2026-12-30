use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct RgbImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>, // RGB8 packed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageMetrics {
    pub width: u32,
    pub height: u32,
    pub mean_luma: f64,
    pub std_luma: f64,
    pub p05_luma: u8,
    pub p50_luma: u8,
    pub p95_luma: u8,
    pub clipped_white_pct: f64,
    pub crushed_black_pct: f64,
    pub histogram_16: [f64; 16],
    pub noise_sigma: f64,
    pub sharpness_score: f64,
    pub mean_r: f64,
    pub mean_g: f64,
    pub mean_b: f64,
    pub rg_ratio: f64,
    pub bg_ratio: f64,
    pub mean_saturation: f64,
    pub grid_luma_3x3: [f64; 9],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurstReport {
    pub frame_count: usize,
    pub interval_ms: u64,
    pub frame_paths: Vec<String>,
    pub frame_mean_luma: Vec<f64>,
    /// 多帧平均亮度的标准差：越大说明 AE 闪烁/亮度抖动越明显
    pub luma_flicker_std: f64,
    /// 相邻帧亮度绝对差均值：反映画面整体变化量
    pub frame_diff_mean: f64,
    /// 相邻帧亮度绝对差第 99 百分位（取各帧对中的最大值）：反映局部运动/拖影强度
    pub frame_diff_p99: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapReport {
    pub source: String,
    pub output: String,
    pub metrics: ImageMetrics,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burst: Option<BurstReport>,
}

// ---------------------------------------------------------------- ffmpeg / RTSP

pub fn find_ffmpeg() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Ok(cur_exe) = std::env::current_exe() {
        if let Some(dir) = cur_exe.parent() {
            let local = dir.join(exe_name);
            if local.is_file() {
                return Some(local);
            }
        }
    }
    if Command::new(exe_name)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from(exe_name));
    }
    None
}

pub fn ffmpeg_version(path: &Path) -> Option<String> {
    let out = Command::new(path).arg("-version").output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().next().map(|l| l.trim().to_string())
}

fn input_args(url: &str) -> Vec<String> {
    let mut v = Vec::new();
    if url.to_ascii_lowercase().starts_with("rtsp") {
        v.extend(["-rtsp_transport".to_string(), "tcp".to_string()]);
    }
    v.extend(["-i".to_string(), url.to_string()]);
    v
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String], timeout_ms: u64) -> Result<()> {
    let mut child = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "error", "-nostdin"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("无法启动 ffmpeg: {}", ffmpeg.display()))?;
    let start = Instant::now();
    loop {
        match child.try_wait()? {
            Some(status) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    let _ = e.read_to_string(&mut err);
                }
                if !status.success() {
                    bail!("ffmpeg 抓取失败(退出码 {:?}): {}", status.code(), err.trim());
                }
                return Ok(());
            }
            None => {
                if start.elapsed() > Duration::from_millis(timeout_ms) {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("ffmpeg 抓取超时 ({} ms)，请检查 RTSP 地址/账号密码/网络", timeout_ms);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn luma_of(img: &RgbImage, idx: usize) -> f64 {
    let p = idx * 3;
    0.299 * img.data[p] as f64 + 0.587 * img.data[p + 1] as f64 + 0.114 * img.data[p + 2] as f64
}

/// 返回 (亮度绝对差均值, 亮度绝对差 p99)
fn frame_diff(a: &RgbImage, b: &RgbImage) -> (f64, f64) {
    let w = a.width.min(b.width) as usize;
    let h = a.height.min(b.height) as usize;
    let step = if w * h > 1920 * 1080 { 4 } else { 2 };
    let mut hist = [0u64; 256];
    let mut sum = 0.0;
    let mut n = 0u64;
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let la = luma_of(a, y * a.width as usize + x);
            let lb = luma_of(b, y * b.width as usize + x);
            let d = (la - lb).abs();
            sum += d;
            n += 1;
            hist[(d.round() as usize).min(255)] += 1;
            x += step;
        }
        y += step;
    }
    if n == 0 {
        return (0.0, 0.0);
    }
    let target = (n as f64 * 0.99) as u64;
    let mut acc = 0u64;
    let mut p99 = 255.0;
    for (i, c) in hist.iter().enumerate() {
        acc += c;
        if acc >= target {
            p99 = i as f64;
            break;
        }
    }
    (sum / n as f64, p99)
}

fn montage(frames: &[RgbImage]) -> RgbImage {
    let cols = frames.len().min(4).max(1) as u32;
    let rows = ((frames.len() as u32) + cols - 1) / cols;
    let cell_h = frames[0].height.min(270);
    let cell_w = ((frames[0].width as u64 * cell_h as u64) / frames[0].height.max(1) as u64).max(1) as u32;
    let gap = 4u32;
    let w = cols * cell_w + (cols - 1) * gap;
    let h = rows * cell_h + (rows - 1) * gap;
    let mut canvas = RgbImage { width: w, height: h, data: vec![40u8; (w * h * 3) as usize] };
    for (i, f) in frames.iter().enumerate() {
        let small = resize_area(f, cell_w, cell_h);
        let cx = (i as u32 % cols) * (cell_w + gap);
        let cy = (i as u32 / cols) * (cell_h + gap);
        blit(&mut canvas, &small, cx, cy);
    }
    canvas
}

/// RTSP（或本地文件/任意 ffmpeg 可读 URL）抓图。burst>1 时一次连接连拍多帧并给出闪烁/帧差指标。
pub fn snap_from_rtsp(
    url: &str,
    out_path: &Path,
    burst: u32,
    interval_ms: u64,
    timeout_ms: u64,
) -> Result<SnapReport> {
    let ffmpeg = find_ffmpeg().context(
        "未找到 ffmpeg：请把 ffmpeg(.exe) 放到与 Novatek-AI-ISPTool 同一目录，或加入系统 PATH（可运行 check-env 自检）",
    )?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    if burst <= 1 {
        let mut args = input_args(url);
        args.extend(["-frames:v".to_string(), "1".to_string(), out_path.display().to_string()]);
        run_ffmpeg(&ffmpeg, &args, timeout_ms)?;
        let rgb = load_png(out_path)?;
        return Ok(SnapReport {
            source: "rtsp_ffmpeg".to_string(),
            output: out_path.display().to_string(),
            metrics: compute_metrics(&rgb),
            burst: None,
        });
    }

    let n = burst.clamp(2, 30) as usize;
    let interval_ms = interval_ms.clamp(20, 5000);
    let stem = out_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "snap".into());
    let dir = out_path.parent().filter(|p| !p.as_os_str().is_empty()).map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let pattern = dir.join(format!("{}_f%d.png", stem));
    let mut args = input_args(url);
    args.extend([
        "-vf".to_string(),
        format!("fps=1000/{}", interval_ms),
        "-frames:v".to_string(),
        n.to_string(),
        "-start_number".to_string(),
        "0".to_string(),
        pattern.display().to_string(),
    ]);
    run_ffmpeg(&ffmpeg, &args, timeout_ms.max(n as u64 * interval_ms + 10_000))?;

    let mut frames = Vec::new();
    let mut paths = Vec::new();
    for i in 0..n {
        let p = dir.join(format!("{}_f{}.png", stem, i));
        if !p.is_file() {
            break;
        }
        frames.push(load_png(&p)?);
        paths.push(p.display().to_string());
    }
    if frames.len() < 2 {
        bail!("连拍只得到 {} 帧，请检查码流是否稳定", frames.len());
    }
    let metrics_all: Vec<ImageMetrics> = frames.iter().map(compute_metrics).collect();
    let means: Vec<f64> = metrics_all.iter().map(|m| m.mean_luma).collect();
    let avg = means.iter().sum::<f64>() / means.len() as f64;
    let flicker = (means.iter().map(|v| (v - avg).powi(2)).sum::<f64>() / means.len() as f64).sqrt();
    let (mut dsum, mut dmax) = (0.0, 0.0f64);
    for pair in frames.windows(2) {
        let (m, p99) = frame_diff(&pair[0], &pair[1]);
        dsum += m;
        dmax = dmax.max(p99);
    }
    save_png(&montage(&frames), out_path)?;
    Ok(SnapReport {
        source: "rtsp_ffmpeg_burst".to_string(),
        output: out_path.display().to_string(),
        metrics: metrics_all[0].clone(),
        burst: Some(BurstReport {
            frame_count: frames.len(),
            interval_ms,
            frame_paths: paths,
            frame_mean_luma: means.iter().map(|v| round2(*v)).collect(),
            luma_flicker_std: round2(flicker),
            frame_diff_mean: round2(dsum / (frames.len() - 1) as f64),
            frame_diff_p99: dmax,
        }),
    })
}

/// 区域平均缩小（比最近邻更适合给 AI 看缩略图，抗锯齿）
pub fn resize_area(src: &RgbImage, dst_w: u32, dst_h: u32) -> RgbImage {
    if dst_w >= src.width && dst_h >= src.height {
        return resize_nearest(src, dst_w, dst_h);
    }
    let mut data = vec![0u8; (dst_w * dst_h * 3) as usize];
    for y in 0..dst_h {
        let y0 = (y as u64 * src.height as u64 / dst_h as u64) as u32;
        let y1 = (((y + 1) as u64 * src.height as u64 / dst_h as u64) as u32).max(y0 + 1).min(src.height);
        let sy = ((y1 - y0) / 4).max(1);
        for x in 0..dst_w {
            let x0 = (x as u64 * src.width as u64 / dst_w as u64) as u32;
            let x1 = (((x + 1) as u64 * src.width as u64 / dst_w as u64) as u32).max(x0 + 1).min(src.width);
            let sx = ((x1 - x0) / 4).max(1);
            let (mut r, mut g, mut b, mut c) = (0u32, 0u32, 0u32, 0u32);
            let mut yy = y0;
            while yy < y1 {
                let mut xx = x0;
                while xx < x1 {
                    let i = ((yy * src.width + xx) * 3) as usize;
                    r += src.data[i] as u32;
                    g += src.data[i + 1] as u32;
                    b += src.data[i + 2] as u32;
                    c += 1;
                    xx += sx;
                }
                yy += sy;
            }
            let d = ((y * dst_w + x) * 3) as usize;
            let c = c.max(1);
            data[d] = (r / c) as u8;
            data[d + 1] = (g / c) as u8;
            data[d + 2] = (b / c) as u8;
        }
    }
    RgbImage { width: dst_w, height: dst_h, data }
}

pub fn save_png(img: &RgbImage, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let file = File::create(path).with_context(|| format!("创建 PNG 文件失败: {}", path.display()))?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, img.width, img.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&img.data)?;
    Ok(())
}

pub fn load_png(path: &Path) -> Result<RgbImage> {
    let file = File::open(path).with_context(|| format!("打开 PNG 文件失败: {}", path.display()))?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    let bytes = &buf[..info.buffer_size()];
    let data = match info.color_type {
        png::ColorType::Rgb => bytes.to_vec(),
        png::ColorType::Rgba => {
            let mut rgb = Vec::with_capacity((info.width * info.height * 3) as usize);
            for chunk in bytes.chunks_exact(4) {
                rgb.extend_from_slice(&chunk[..3]);
            }
            rgb
        }
        png::ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity((info.width * info.height * 3) as usize);
            for &g in bytes {
                rgb.extend_from_slice(&[g, g, g]);
            }
            rgb
        }
        other => bail!("不支持的 PNG 颜色类型: {:?}", other),
    };
    Ok(RgbImage {
        width: info.width,
        height: info.height,
        data,
    })
}

pub fn compute_metrics(img: &RgbImage) -> ImageMetrics {
    let w = img.width as usize;
    let h = img.height as usize;
    let n = (w * h).max(1) as f64;

    let mut luma = vec![0u8; w * h];
    let mut hist = [0u64; 256];
    let mut hist16 = [0u64; 16];
    let mut sum_y = 0.0;
    let mut sum_y2 = 0.0;
    let mut sum_r = 0.0;
    let mut sum_g = 0.0;
    let mut sum_b = 0.0;
    let mut sum_sat = 0.0;
    let mut clipped = 0u64;
    let mut crushed = 0u64;
    let mut grid_sum = [0.0f64; 9];
    let mut grid_cnt = [0u64; 9];

    for row in 0..h {
        let gy = (row * 3 / h).min(2);
        for col in 0..w {
            let idx = row * w + col;
            let p = idx * 3;
            let r = img.data[p] as f64;
            let g = img.data[p + 1] as f64;
            let b = img.data[p + 2] as f64;
            let y_f = 0.299 * r + 0.587 * g + 0.114 * b;
            let y_u = y_f.round().clamp(0.0, 255.0) as u8;
            luma[idx] = y_u;
            hist[y_u as usize] += 1;
            hist16[(y_u / 16) as usize] += 1;
            if y_u >= 245 {
                clipped += 1;
            }
            if y_u <= 10 {
                crushed += 1;
            }
            sum_y += y_f;
            sum_y2 += y_f * y_f;
            sum_r += r;
            sum_g += g;
            sum_b += b;

            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            if max_c > 1.0 {
                sum_sat += (max_c - min_c) / max_c;
            }

            let gx = (col * 3 / w).min(2);
            let gi = gy * 3 + gx;
            grid_sum[gi] += y_f;
            grid_cnt[gi] += 1;
        }
    }

    let mean_luma = sum_y / n;
    let var_luma = (sum_y2 / n - mean_luma * mean_luma).max(0.0);
    let std_luma = var_luma.sqrt();

    let pct_at = |ratio: f64| -> u8 {
        let target = (n * ratio) as u64;
        let mut acc = 0u64;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= target {
                return i as u8;
            }
        }
        255
    };

    // Estimate noise (MAD of Laplacian on flat patches) and sharpness (mean gradient energy on edges)
    let mut flat_lap: Vec<f64> = Vec::new();
    let mut grad_sum = 0.0;
    let mut grad_cnt = 0u64;
    let step = if w * h > 1920 * 1080 { 2 } else { 1 };
    let mut row = 1usize;
    while row + 1 < h {
        let mut col = 1usize;
        while col + 1 < w {
            let c = luma[row * w + col] as f64;
            let l = luma[row * w + col - 1] as f64;
            let r = luma[row * w + col + 1] as f64;
            let u = luma[(row - 1) * w + col] as f64;
            let d = luma[(row + 1) * w + col] as f64;
            let gx = (r - l).abs();
            let gy = (d - u).abs();
            let gmag = gx + gy;
            if gmag > 24.0 {
                grad_sum += gmag;
                grad_cnt += 1;
            }
            if gmag < 12.0 && c > 15.0 && c < 240.0 {
                let lap = (4.0 * c - l - r - u - d).abs();
                flat_lap.push(lap);
            }
            col += step;
        }
        row += step;
    }

    let noise_sigma = if flat_lap.len() >= 32 {
        flat_lap.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let med = flat_lap[flat_lap.len() / 2];
        // Scale factor for discrete 4-neighbor Laplacian on Gaussian noise
        round2(med * 1.4826 / 20.0f64.sqrt())
    } else {
        0.0
    };
    let sharpness_score = if grad_cnt > 0 {
        round2(grad_sum / grad_cnt as f64)
    } else {
        0.0
    };

    let mean_r = sum_r / n;
    let mean_g = sum_g / n;
    let mean_b = sum_b / n;
    let mut histogram_16 = [0.0; 16];
    for i in 0..16 {
        histogram_16[i] = round2(hist16[i] as f64 * 100.0 / n);
    }
    let mut grid_luma_3x3 = [0.0; 9];
    for i in 0..9 {
        grid_luma_3x3[i] = if grid_cnt[i] > 0 {
            round2(grid_sum[i] / grid_cnt[i] as f64)
        } else {
            0.0
        };
    }

    ImageMetrics {
        width: img.width,
        height: img.height,
        mean_luma: round2(mean_luma),
        std_luma: round2(std_luma),
        p05_luma: pct_at(0.05),
        p50_luma: pct_at(0.50),
        p95_luma: pct_at(0.95),
        clipped_white_pct: round2(clipped as f64 * 100.0 / n),
        crushed_black_pct: round2(crushed as f64 * 100.0 / n),
        histogram_16,
        noise_sigma,
        sharpness_score,
        mean_r: round2(mean_r),
        mean_g: round2(mean_g),
        mean_b: round2(mean_b),
        rg_ratio: round2(mean_r / mean_g.max(1.0)),
        bg_ratio: round2(mean_b / mean_g.max(1.0)),
        mean_saturation: round2(sum_sat / n),
        grid_luma_3x3,
    }
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn find_high_detail_roi(img: &RgbImage, roi_w: u32, roi_h: u32) -> (u32, u32, u32, u32) {
    let w = img.width.min(roi_w);
    let h = img.height.min(roi_h);
    if img.width <= w && img.height <= h {
        return (0, 0, w, h);
    }
    let mut best_score = -1.0f64;
    let mut best_xy = ((img.width - w) / 2, (img.height - h) / 2);
    let step_x = (w / 2).max(16);
    let step_y = (h / 2).max(16);
    let mut y = 0u32;
    while y + h <= img.height {
        let mut x = 0u32;
        while x + w <= img.width {
            let mut score = 0.0f64;
            let mut py = y + 1;
            while py + 1 < y + h {
                let mut px = x + 1;
                while px + 1 < x + w {
                    let i0 = ((py * img.width + px) * 3) as usize;
                    let ir = ((py * img.width + px + 1) * 3) as usize;
                    let id = (((py + 1) * img.width + px) * 3) as usize;
                    let g = (img.data[i0 + 1] as i32 - img.data[ir + 1] as i32).abs()
                        + (img.data[i0 + 1] as i32 - img.data[id + 1] as i32).abs();
                    score += g as f64;
                    px += 4;
                }
                py += 4;
            }
            if score > best_score {
                best_score = score;
                best_xy = (x, y);
            }
            x += step_x;
        }
        y += step_y;
    }
    (best_xy.0, best_xy.1, w, h)
}

fn resize_nearest(src: &RgbImage, dst_w: u32, dst_h: u32) -> RgbImage {
    let mut data = vec![0u8; (dst_w * dst_h * 3) as usize];
    for y in 0..dst_h {
        let sy = (y as u64 * src.height as u64 / dst_h as u64) as u32;
        for x in 0..dst_w {
            let sx = (x as u64 * src.width as u64 / dst_w as u64) as u32;
            let s = ((sy * src.width + sx) * 3) as usize;
            let d = ((y * dst_w + x) * 3) as usize;
            data[d..d + 3].copy_from_slice(&src.data[s..s + 3]);
        }
    }
    RgbImage {
        width: dst_w,
        height: dst_h,
        data,
    }
}

fn blit(dst: &mut RgbImage, src: &RgbImage, dst_x: u32, dst_y: u32) {
    for y in 0..src.height {
        if dst_y + y >= dst.height {
            break;
        }
        let max_w = src.width.min(dst.width.saturating_sub(dst_x));
        let s = (y * src.width * 3) as usize;
        let d = (((dst_y + y) * dst.width + dst_x) * 3) as usize;
        let len = (max_w * 3) as usize;
        dst.data[d..d + len].copy_from_slice(&src.data[s..s + len]);
    }
}

fn crop(src: &RgbImage, x: u32, y: u32, w: u32, h: u32) -> RgbImage {
    let x = x.min(src.width.saturating_sub(1));
    let y = y.min(src.height.saturating_sub(1));
    let w = w.min(src.width - x).max(1);
    let h = h.min(src.height - y).max(1);
    let mut data = vec![0u8; (w * h * 3) as usize];
    for row in 0..h {
        let s = (((y + row) * src.width + x) * 3) as usize;
        let d = (row * w * 3) as usize;
        let len = (w * 3) as usize;
        data[d..d + len].copy_from_slice(&src.data[s..s + len]);
    }
    RgbImage { width: w, height: h, data }
}

fn draw_rect_outline(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) {
    let x2 = (x + w.saturating_sub(1)).min(img.width.saturating_sub(1));
    let y2 = (y + h.saturating_sub(1)).min(img.height.saturating_sub(1));
    for px in x..=x2 {
        for py in [y, y2] {
            let p = ((py * img.width + px) * 3) as usize;
            img.data[p..p + 3].copy_from_slice(&color);
        }
    }
    for py in y..=y2 {
        for px in [x, x2] {
            let p = ((py * img.width + px) * 3) as usize;
            img.data[p..p + 3].copy_from_slice(&color);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareReport {
    pub output: String,
    pub roi: [u32; 4],
    pub before: ImageMetrics,
    pub after: ImageMetrics,
    pub delta: serde_json::Value,
}

pub fn compare_images(
    before_path: &Path,
    after_path: &Path,
    out_path: &Path,
    roi_opt: Option<[u32; 4]>,
) -> Result<CompareReport> {
    let mut before = load_png(before_path)?;
    let mut after = load_png(after_path)?;
    if before.width != after.width || before.height != after.height {
        after = resize_nearest(&after, before.width, before.height);
    }

    let m_before = compute_metrics(&before);
    let m_after = compute_metrics(&after);

    let (rx, ry, rw, rh) = match roi_opt {
        Some([x, y, w, h]) => (
            x.min(before.width.saturating_sub(1)),
            y.min(before.height.saturating_sub(1)),
            w.min(before.width).max(16),
            h.min(before.height).max(16),
        ),
        None => find_high_detail_roi(&before, (before.width / 3).clamp(128, 360), (before.height / 3).clamp(96, 240)),
    };

    let roi_before = crop(&before, rx, ry, rw, rh);
    let roi_after = crop(&after, rx, ry, rw, rh);

    // Draw yellow box on full overview copies so AI knows where the zoom crop comes from
    draw_rect_outline(&mut before, rx, ry, rw, rh, [255, 220, 0]);
    draw_rect_outline(&mut after, rx, ry, rw, rh, [255, 220, 0]);

    let gap = 4u32;
    let panel_w = before.width.min(640);
    let panel_h = ((before.height as u64 * panel_w as u64) / before.width.max(1) as u64) as u32;
    let top_l = if before.width == panel_w { before } else { resize_area(&before, panel_w, panel_h) };
    let top_r = if after.width == panel_w { after } else { resize_area(&after, panel_w, panel_h) };

    let zoom_h = ((roi_before.height as u64 * panel_w as u64) / roi_before.width.max(1) as u64).min(360) as u32;
    let bot_l = resize_nearest(&roi_before, panel_w, zoom_h.max(64));
    let bot_r = resize_nearest(&roi_after, panel_w, zoom_h.max(64));

    let out_w = panel_w * 2 + gap;
    let out_h = panel_h + gap + bot_l.height;
    let mut canvas = RgbImage {
        width: out_w,
        height: out_h,
        data: vec![40u8; (out_w * out_h * 3) as usize],
    };
    blit(&mut canvas, &top_l, 0, 0);
    blit(&mut canvas, &top_r, panel_w + gap, 0);
    blit(&mut canvas, &bot_l, 0, panel_h + gap);
    blit(&mut canvas, &bot_r, panel_w + gap, panel_h + gap);
    save_png(&canvas, out_path)?;

    let delta = serde_json::json!({
        "mean_luma": round2(m_after.mean_luma - m_before.mean_luma),
        "std_luma": round2(m_after.std_luma - m_before.std_luma),
        "clipped_white_pct": round2(m_after.clipped_white_pct - m_before.clipped_white_pct),
        "crushed_black_pct": round2(m_after.crushed_black_pct - m_before.crushed_black_pct),
        "noise_sigma": round2(m_after.noise_sigma - m_before.noise_sigma),
        "sharpness_score": round2(m_after.sharpness_score - m_before.sharpness_score),
        "rg_ratio": round2(m_after.rg_ratio - m_before.rg_ratio),
        "bg_ratio": round2(m_after.bg_ratio - m_before.bg_ratio),
        "mean_saturation": round2(m_after.mean_saturation - m_before.mean_saturation),
    });

    Ok(CompareReport {
        output: out_path.display().to_string(),
        roi: [rx, ry, rw, rh],
        before: m_before,
        after: m_after,
        delta,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic(w: u32, h: u32, base: u8) -> RgbImage {
        let mut data = vec![base; (w * h * 3) as usize];
        // 右半边亮条纹产生边缘能量
        for r in 0..h {
            for c in (w / 2)..w {
                let p = ((r * w + c) * 3) as usize;
                data[p] = 200;
                data[p + 1] = 200;
                data[p + 2] = 200;
            }
        }
        RgbImage { width: w, height: h, data }
    }

    #[test]
    fn metrics_and_diff_work() {
        let a = synthetic(64, 48, 120);
        let m = compute_metrics(&a);
        assert!(m.mean_luma > 150.0 && m.mean_luma < 170.0);
        assert!(m.sharpness_score > 10.0);
        let b = synthetic(64, 48, 100);
        let (mean, p99) = frame_diff(&a, &b);
        assert!(mean > 5.0 && mean < 15.0, "mean={}", mean);
        assert!(p99 >= 19.0);
    }

    #[test]
    fn rtsp_burst_pipeline_with_local_file() {
        let Some(ff) = find_ffmpeg() else {
            eprintln!("跳过: 本机无 ffmpeg");
            return;
        };
        let tmp = std::env::temp_dir().join(format!("novatek_ai_burst_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let video = tmp.join("t.mp4");
        let st = Command::new(&ff)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=duration=2:size=320x240:rate=10", "-pix_fmt", "yuv420p"])
            .arg(&video)
            .status()
            .unwrap();
        assert!(st.success());
        let out = tmp.join("b.png");
        let rep = snap_from_rtsp(&video.display().to_string(), &out, 4, 200, 20_000).unwrap();
        let b = rep.burst.unwrap();
        assert_eq!(b.frame_count, 4);
        assert!(b.frame_diff_mean > 0.0);
        assert!(out.exists());
        let single = tmp.join("s.png");
        let rep1 = snap_from_rtsp(&video.display().to_string(), &single, 1, 0, 20_000).unwrap();
        assert_eq!(rep1.metrics.width, 320);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
