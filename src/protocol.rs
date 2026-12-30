use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const SIG_CBW: &[u8; 4] = b"USBC";
pub const SIG_CSW: &[u8; 4] = b"USBS";
pub const DEFAULT_PORT: u16 = 8888;
pub const ISP_DEVICE_PATH: &str = "/dev/nvt_isp";

// Linux ARM32 _IOC encoding (pointer size = 4 for isp_demon protocol)
pub const fn ioc(dir: u32, ty: u8, nr: u32, size: u32) -> u32 {
    (dir << 30) | (size << 16) | ((ty as u32) << 8) | nr
}
pub const fn ior(ty: u8, nr: u32) -> u32 {
    ioc(2, ty, nr, 4)
}
pub const fn iow(ty: u8, nr: u32) -> u32 {
    ioc(1, ty, nr, 4)
}
pub const fn iowr(ty: u8, nr: u32) -> u32 {
    ioc(3, ty, nr, 4)
}

// ioctl 命令号与 ITEM 编号全部由 tools/gen_sdk_bindings.py 从 SDK 头文件生成
pub use crate::sdk_gen::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SizeTables {
    pub isp: Vec<u32>,
    pub ae: Vec<u32>,
    pub awb: Vec<u32>,
    pub iq: Vec<u32>,
    /// AF 驱动可能未加载（定焦机型），此时为空
    #[serde(default)]
    pub af: Vec<u32>,
}

impl SizeTables {
    pub fn check(&self, group: char, item: usize, expected: usize) -> Result<()> {
        let tab = match group {
            'c' => &self.isp,
            'e' => &self.ae,
            'w' => &self.awb,
            'q' => &self.iq,
            'f' => &self.af,
            _ => bail!("未知 ioctl 组: {}", group),
        };
        let actual = tab
            .get(item)
            .copied()
            .with_context(|| format!("size_tab['{}'][{}] 不存在", group, item))? as usize;
        if actual != expected {
            bail!(
                "结构体尺寸不匹配! 组='{}' item={} 板端={} 字节, 工具预期={} 字节 (已拒绝读写以保护设备内存)",
                group,
                item,
                actual,
                expected
            );
        }
        Ok(())
    }
}

pub struct IspClient {
    stream: TcpStream,
    tag: u32,
    pub demon_version: u32,
    pub magic: String,
    pub isp_fd: i32,
    pub size_tables: SizeTables,
}

impl IspClient {
    pub fn connect(ip: &str, port: u16, timeout_ms: u64) -> Result<Self> {
        let addr_str = format!("{}:{}", ip, port);
        let addr = addr_str
            .to_socket_addrs()
            .with_context(|| format!("无法解析地址 {}", addr_str))?
            .next()
            .with_context(|| format!("未解析到有效地址 {}", addr_str))?;
        let timeout = Duration::from_millis(timeout_ms);
        let stream = TcpStream::connect_timeout(&addr, timeout).with_context(|| {
            format!(
                "无法连接板端 isp_demon ({})，请确认设备已上电且已运行 533isp_demon_uclibc",
                addr_str
            )
        })?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        let _ = stream.set_nodelay(true);

        let mut client = Self {
            stream,
            tag: 0,
            demon_version: 0,
            magic: String::new(),
            isp_fd: -1,
            size_tables: SizeTables {
                isp: Vec::new(),
                ae: Vec::new(),
                awb: Vec::new(),
                iq: Vec::new(),
                af: Vec::new(),
            },
        };

        let (st, ver_buf) = client.xfer(0x81, 0, 0, 4, &[])?;
        if st != 0 {
            bail!("DEMON_VER 失败: status={}", st);
        }
        client.demon_version = u32::from_le_bytes(ver_buf[..4].try_into().unwrap());

        let (st, magic_buf) = client.xfer(0x81, 0, 1, 4, &[])?;
        if st != 0 {
            bail!("DEMON_MAGIC 失败: status={}", st);
        }
        client.magic = String::from_utf8_lossy(&magic_buf).trim_end_matches('\0').to_string();

        // 533isp_demon_uclibc: subcmd=2 is GET_FD, subcmd=3 is OPEN(payload+4, O_RDWR), subcmd=4 is CLOSE
        let (st, fd_buf) = client.xfer(0x81, 0, 2, 4, &[])?;
        if st != 0 {
            bail!("GET_FD 失败: status={}", st);
        }
        let mut fd = i32::from_le_bytes(fd_buf[..4].try_into().unwrap());
        if fd < 0 {
            // 4-byte fd header + device path string to match 533isp_demon_uclibc protocol
            let mut payload = vec![0u8; 64];
            payload[4..4 + ISP_DEVICE_PATH.len()].copy_from_slice(ISP_DEVICE_PATH.as_bytes());
            let (st_open, _) = client.xfer(0x41, 0, 3, payload.len() as u32, &payload)?;
            if st_open != 0 {
                bail!("打开板端设备 {} 失败: status={}", ISP_DEVICE_PATH, st_open);
            }
            let (st_fd, fd_buf2) = client.xfer(0x81, 0, 2, 4, &[])?;
            if st_fd != 0 {
                bail!("OPEN 后 GET_FD 失败: status={}", st_fd);
            }
            fd = i32::from_le_bytes(fd_buf2[..4].try_into().unwrap());
            if fd < 0 {
                bail!("板端返回无效 ISP_FD={}", fd);
            }
        }
        client.isp_fd = fd;
        client.size_tables = client.fetch_size_tables()?;
        Ok(client)
    }

    fn next_tag(&mut self) -> u32 {
        self.tag = self.tag.wrapping_add(1);
        self.tag
    }

    pub fn xfer(
        &mut self,
        cmd_type: u8,
        fd_idx: u8,
        subcmd: u32,
        tx_len: u32,
        data: &[u8],
    ) -> Result<(u8, Vec<u8>)> {
        let tag = self.next_tag();
        let mut cbw = [0u8; 32];
        cbw[0..4].copy_from_slice(SIG_CBW);
        cbw[4..8].copy_from_slice(&tag.to_le_bytes());
        cbw[8..12].copy_from_slice(&tx_len.to_le_bytes());
        cbw[12] = cmd_type;
        cbw[13] = fd_idx;
        cbw[14] = 0;
        cbw[15..19].copy_from_slice(&subcmd.to_le_bytes());

        self.stream
            .write_all(&cbw)
            .with_context(|| format!("发送 CBW 失败 (subcmd={:#x})", subcmd))?;

        if (cmd_type == 0x02 || (cmd_type & 0x40) != 0) && !data.is_empty() {
            self.stream
                .write_all(data)
                .with_context(|| format!("发送数据载荷失败 (len={})", data.len()))?;
        }

        let mut resp = Vec::new();
        if (cmd_type & 0x80) != 0 && tx_len > 0 {
            resp.resize(tx_len as usize, 0);
            self.stream
                .read_exact(&mut resp)
                .with_context(|| format!("接收响应数据失败 (expected={})", tx_len))?;
        }

        let mut csw = [0u8; 16];
        self.stream
            .read_exact(&mut csw)
            .with_context(|| "接收 CSW 失败")?;
        let rtag = u32::from_le_bytes(csw[4..8].try_into().unwrap());
        let status = csw[12];
        if &csw[0..4] != SIG_CSW {
            // Some daemon builds still verify tag; warn only if magic looks corrupted
            let sig_str = String::from_utf8_lossy(&csw[0..4]);
            if sig_str != "USBS" {
                bail!("CSW 签名异常: {:?} (subcmd={:#x})", sig_str, subcmd);
            }
        }
        if rtag != tag {
            bail!("CSW tag 不匹配: 发送={} 收到={}", tag, rtag);
        }
        Ok((status, resp))
    }

    pub fn ioctl_get(&mut self, cmd: u32, req: &[u8]) -> Result<Vec<u8>> {
        let (st, resp) = self.xfer(0xC2, 0, cmd, req.len() as u32, req)?;
        if st != 0 {
            bail!("ioctl_get(0x{:08X}, len={}) 失败: status={}", cmd, req.len(), st);
        }
        Ok(resp)
    }

    pub fn ioctl_set(&mut self, cmd: u32, payload: &[u8]) -> Result<()> {
        let (st, _) = self.xfer(0x02, 0, cmd, payload.len() as u32, payload)?;
        if st != 0 {
            bail!(
                "ioctl_set(0x{:08X}, len={}) 失败: status={}",
                cmd,
                payload.len(),
                st
            );
        }
        Ok(())
    }

    fn parse_size_tab(raw: &[u8], count: usize) -> Vec<u32> {
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let off = i * 8 + 4;
            if off + 4 <= raw.len() {
                out.push(u32::from_le_bytes(raw[off..off + 4].try_into().unwrap()));
            } else {
                out.push(0);
            }
        }
        out
    }

    pub fn fetch_size_tables(&mut self) -> Result<SizeTables> {
        let isp_raw = self.ioctl_get(ISP_IOC_GET_SIZE_TAB, &vec![0u8; 640])?;
        let ae_raw = self.ioctl_get(AE_IOC_GET_SIZE_TAB, &vec![0u8; 480])?;
        let awb_raw = self.ioctl_get(AWB_IOC_GET_SIZE_TAB, &vec![0u8; 480])?;
        let iq_raw = self.ioctl_get(IQ_IOC_GET_SIZE_TAB, &vec![0u8; 792])?;
        // AF 驱动（nvt_af.ko）在定焦机型上可能不存在：失败不影响其余模块
        let af = match self.ioctl_get(AF_IOC_GET_SIZE_TAB, &vec![0u8; 400]) {
            Ok(raw) => Self::parse_size_tab(&raw, 50),
            Err(_) => Vec::new(),
        };
        Ok(SizeTables {
            isp: Self::parse_size_tab(&isp_raw, 80),
            ae: Self::parse_size_tab(&ae_raw, 60),
            awb: Self::parse_size_tab(&awb_raw, 60),
            iq: Self::parse_size_tab(&iq_raw, 99),
            af,
        })
    }

    pub fn get_versions(&mut self) -> Result<(u32, u32, u32, u32, Option<u32>)> {
        let isp = u32::from_le_bytes(self.ioctl_get(ISP_IOC_GET_VERSION, &[0; 4])?[..4].try_into().unwrap());
        let ae = u32::from_le_bytes(self.ioctl_get(AE_IOC_GET_VERSION, &[0; 4])?[..4].try_into().unwrap());
        let awb = u32::from_le_bytes(self.ioctl_get(AWB_IOC_GET_VERSION, &[0; 4])?[..4].try_into().unwrap());
        let iq = u32::from_le_bytes(self.ioctl_get(IQ_IOC_GET_VERSION, &[0; 4])?[..4].try_into().unwrap());
        let af = self
            .ioctl_get(AF_IOC_GET_VERSION, &[0; 4])
            .ok()
            .map(|b| u32::from_le_bytes(b[..4].try_into().unwrap()));
        Ok((isp, ae, awb, iq, af))
    }

    pub fn wait_vd(&mut self, isp_id: u32, frames: u32) -> Result<()> {
        if frames == 0 {
            return Ok(());
        }
        let mut req = [0u8; 12];
        req[0..4].copy_from_slice(&isp_id.to_le_bytes());
        req[4..8].copy_from_slice(&500u32.to_le_bytes()); // timeout ms
        for _ in 0..frames {
            // Fall back to short sleep if board returns non-zero (e.g. sensor idle)
            if self.ioctl_get(ISP_IOC_GET_WAIT_VD, &req).is_err() {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
        Ok(())
    }

    pub fn reload_cfg(&mut self, isp_id: u32, remote_path: &str) -> Result<()> {
        let bytes = remote_path.as_bytes();
        if bytes.len() >= 256 {
            bail!("板端路径长度超过 255 字节: {}", remote_path);
        }
        let mut payload = vec![0u8; 260];
        payload[0..4].copy_from_slice(&isp_id.to_le_bytes());
        payload[4..4 + bytes.len()].copy_from_slice(bytes);
        self.ioctl_set(AE_IOC_RLD_CONFIG, &payload)?;
        self.ioctl_set(AWB_IOC_RLD_CONFIG, &payload)?;
        self.ioctl_set(IQ_IOC_RLD_CONFIG, &payload)?;
        // AF 为可选驱动，失败不阻断
        let _ = self.ioctl_set(AF_IOC_RLD_CONFIG, &payload);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_codes_match_real_tool_log() {
        // Real captures from NT98533_ISPTool_v1.1.3.0/tool.log
        assert_eq!(IQ_IOC_SET_GAMMA, 0x4004_7123);
        assert_eq!(AE_IOC_GET_STATUS, 0xC004_652B);
        assert_eq!(IQ_IOC_SET_OB, 0x4004_711F);
        // Verified against probe_ispd.py
        assert_eq!(ISP_IOC_GET_VERSION, 0x8004_6300);
        assert_eq!(ISP_IOC_GET_SIZE_TAB, 0x8004_6301);
        assert_eq!(ISP_IOC_GET_FUNC, 0x8004_6302);
        assert_eq!(ISP_IOC_GET_YUV, 0xC004_6303);
        assert_eq!(ISP_IOC_SET_YUV, 0x4004_6303);
        assert_eq!(ISP_IOC_GET_SENSOR_INFO, 0x8004_6307);
    }
}
