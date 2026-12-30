mod cfg;
mod guide;
mod http_snap;
mod image_ops;
mod mock;
mod modules;
mod protocol;
mod sdk_gen;
mod structs;
mod structs_gen;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::path::PathBuf;

use crate::protocol::{IspClient, DEFAULT_PORT, ISP_IOC_GET_FUNC, ISP_IOC_GET_SENSOR_INFO};
use crate::structs::{IsptFunc, IsptSensorInfo, WireStruct, ISP_ID_MAX_NUM, ISP_YUV_OUT_CH};

#[derive(Parser)]
#[command(
    name = "Novatek-AI-ISPTool",
    version,
    about = "Novatek NT98533 AI 专用 ISP 调试工具（v1.0.0 最终版：RTSP 主抓图 + 全量在线 AE/AWB/AF/IQ 模块）"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 检查本机环境（ffmpeg 路径与版本）
    CheckEnv,
    /// 打印内置的 AI 操作手册、场景→模块速查表与调参安全守则
    Guide,
    /// 列出所有支持读写的 ISP/AE/AWB/AF/IQ 模块与范围说明
    ListModules,
    /// 探测设备连接、Sensor、通道分辨率及实时 3A 状态
    Probe {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 备份所有支持模块的原始参数字节到本地 JSON（调参前必做）
    Backup {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 从备份文件无损回滚全部或指定模块参数
    Rollback {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, alias = "in")]
        input: PathBuf,
        #[arg(long)]
        modules: Option<String>,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 抓取当前画面 PNG 并输出客观画质指标（主通道 RTSP + 可选多帧连拍；备选网页端 HTTP）
    Snap {
        /// RTSP 地址（主通道，例: rtsp://admin:<password>@<ip>:554/live/main；优先使用同目录或 PATH 中的 ffmpeg）
        #[arg(long)]
        rtsp: Option<String>,
        /// 连拍帧数（默认 1；设 2~30 可测 3DNR 运动拖影与 AE 闪烁，out 输出拼图，单帧保存为 <stem>_fN.png）
        #[arg(long, default_value_t = 1)]
        burst: u32,
        /// 连拍帧间隔毫秒（默认 200 ms）
        #[arg(long, default_value_t = 200)]
        interval_ms: u64,
        /// 可选：网页端抓图完整 URL（例: http://admin:<password>@<ip>/action/snap?cam=0&stream=0）
        #[arg(long)]
        snap_url: Option<String>,
        /// 可选：配合 --web-user / --web-pass 拼装默认网页端抓图路径
        #[arg(long)]
        ip: Option<String>,
        #[arg(long)]
        web_user: Option<String>,
        #[arg(long)]
        web_pass: Option<String>,
        #[arg(long, default_value_t = http_snap::DEFAULT_WEB_PORT)]
        web_port: u16,
        #[arg(long, default_value = http_snap::DEFAULT_WEB_SNAP_PATH)]
        web_path: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 10000)]
        timeout_ms: u64,
    },
    /// 生成 Before/After 整图 + 100% 局部细节放大对比图与指标差值
    Compare {
        #[arg(long)]
        before: PathBuf,
        #[arg(long)]
        after: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// 可选裁剪区域 x,y,w,h
        #[arg(long)]
        roi: Option<String>,
    },
    /// 读取指定模块当前参数（JSON 输出）
    Get {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        module: String,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 按 JSON 局部 Patch 修改指定模块参数（Read-Modify-Write + SDK 范围校验）
    Set {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        module: String,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        json_file: Option<PathBuf>,
        #[arg(long, default_value_t = 3)]
        wait_frames: u32,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 导出板端当前参数到标准 Novatek .cfg（保留未改 section 和原换行格式）
    ExportCfg {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        #[arg(long)]
        base: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 对比两个 Novatek .cfg 文件差异
    DiffCfg {
        #[arg(long)]
        a: PathBuf,
        #[arg(long)]
        b: PathBuf,
    },
    /// 热重载板端指定路径的 .cfg 文件
    ReloadCfg {
        #[arg(long)]
        ip: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = 0)]
        isp_id: u32,
        #[arg(long)]
        remote_path: String,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// 启动本地模拟 isp_demon 服务（离线自测用）
    #[command(hide = true)]
    MockServer {
        #[arg(long, default_value_t = 18888)]
        port: u16,
    },
}

fn parse_roi(s: &str) -> Result<[u32; 4]> {
    let parts: Vec<u32> = s
        .split(',')
        .map(|p| p.trim().parse::<u32>())
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("roi 格式应为 x,y,w,h")?;
    if parts.len() != 4 {
        bail!("roi 必须包含 4 个整数: x,y,w,h");
    }
    Ok([parts[0], parts[1], parts[2], parts[3]])
}

fn print_json(v: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::CheckEnv => {
            let ff = image_ops::find_ffmpeg();
            let ver = ff.as_deref().and_then(image_ops::ffmpeg_version);
            print_json(&json!({
                "tool": "Novatek-AI-ISPTool",
                "version": env!("CARGO_PKG_VERSION"),
                "module_count": modules::list_modules().len(),
                "ffmpeg_found": ff.is_some(),
                "ffmpeg_path": ff.map(|p| p.display().to_string()),
                "ffmpeg_version": ver,
                "hint": if ver.is_none() {
                    "请把 ffmpeg(.exe) 放到与 Novatek-AI-ISPTool 同目录或加入 PATH 以启用 RTSP 抓图"
                } else {
                    "环境就绪，可直接用 --rtsp 抓图与连拍"
                }
            }))
        }
        Commands::Guide => {
            print!("{}", guide::AI_GUIDE);
            Ok(())
        }
        Commands::ListModules => print_json(&modules::list_modules()),
        Commands::Probe { ip, port, isp_id, timeout_ms } => {
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let (isp_v, ae_v, awb_v, iq_v, af_v) = client.get_versions()?;

            let mut func_req = IsptFunc::default();
            func_req.id = isp_id;
            let func = IsptFunc::from_bytes(&client.ioctl_get(ISP_IOC_GET_FUNC, &func_req.to_bytes())?)?;
            let channels: Vec<_> = (0..ISP_YUV_OUT_CH)
                .filter_map(|i| {
                    let s = func.func_info.yuv_out_ch[i];
                    if s.w > 0 && s.h > 0 {
                        Some(json!({ "pid": i, "width": s.w, "height": s.h }))
                    } else {
                        None
                    }
                })
                .collect();

            let sen = IsptSensorInfo::from_bytes(&client.ioctl_get(ISP_IOC_GET_SENSOR_INFO, &IsptSensorInfo::default().to_bytes())?)?;
            let sensors: Vec<String> = (0..ISP_ID_MAX_NUM)
                .map(|i| {
                    let end = sen.name[i].iter().position(|&b| b == 0).unwrap_or(sen.name[i].len());
                    String::from_utf8_lossy(&sen.name[i][..end]).to_string()
                })
                .filter(|n| !n.is_empty() && n != "NULL")
                .collect();

            let ae_status = modules::get_module(&mut client, isp_id, "ae_status").ok();
            let awb_status = modules::get_module(&mut client, isp_id, "awb_status").ok();
            let ui = modules::get_module(&mut client, isp_id, "ui").ok();

            print_json(&json!({
                "connected": format!("{}:{}", ip, port),
                "isp_id": isp_id,
                "demon_version": format!("0x{:08x}", client.demon_version),
                "magic": client.magic,
                "isp_fd": client.isp_fd,
                "af_available": af_v.is_some() && !client.size_tables.af.is_empty(),
                "versions": {
                    "isp": format!("0x{:08x}", isp_v),
                    "ae": format!("0x{:08x}", ae_v),
                    "awb": format!("0x{:08x}", awb_v),
                    "iq": format!("0x{:08x}", iq_v),
                    "af": af_v.map(|v| format!("0x{:08x}", v)),
                },
                "sensors": sensors,
                "video_channels": channels,
                "ae_status": ae_status,
                "awb_status": awb_status,
                "ui": ui,
            }))
        }
        Commands::Backup { ip, port, isp_id, out, timeout_ms } => {
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let bak = modules::backup_all(&mut client, isp_id)?;
            if let Some(p) = out.parent() {
                if !p.as_os_str().is_empty() {
                    std::fs::create_dir_all(p)?;
                }
            }
            std::fs::write(&out, serde_json::to_string_pretty(&bak)?)?;
            print_json(&json!({
                "output": out.display().to_string(),
                "saved_items": bak.items.len(),
                "skipped": bak.skipped,
            }))
        }
        Commands::Rollback { ip, port, input, modules: mod_list, timeout_ms } => {
            let text = std::fs::read_to_string(&input)
                .with_context(|| format!("读取备份失败: {}", input.display()))?;
            let bak: modules::BackupFile = serde_json::from_str(&text)?;
            let filter: Option<Vec<String>> = mod_list.map(|s| {
                s.split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            });
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let (restored, skipped) = modules::rollback_from_backup(&mut client, &bak, filter.as_deref())?;
            print_json(&json!({
                "restored_count": restored.len(),
                "restored": restored,
                "skipped": skipped,
            }))
        }
        Commands::Snap {
            rtsp,
            burst,
            interval_ms,
            snap_url,
            ip,
            web_user,
            web_pass,
            web_port,
            web_path,
            out,
            timeout_ms,
        } => {
            let report = if let Some(url) = rtsp {
                image_ops::snap_from_rtsp(&url, &out, burst, interval_ms, timeout_ms)?
            } else if let Some(url) = snap_url {
                http_snap::snap_from_http(&url, web_user.as_deref(), web_pass.as_deref(), &out, timeout_ms)?
            } else if let Some(ip_str) = ip {
                let url = http_snap::build_snap_url(&ip_str, web_port, &web_path);
                http_snap::snap_from_http(&url, web_user.as_deref(), web_pass.as_deref(), &out, timeout_ms)?
            } else {
                bail!("请提供 --rtsp <RTSP地址>（推荐），或 --snap-url / --ip 走网页端抓图");
            };
            print_json(&report)
        }
        Commands::Compare { before, after, out, roi } => {
            let roi_arr = match roi {
                Some(s) => Some(parse_roi(&s)?),
                None => None,
            };
            let report = image_ops::compare_images(&before, &after, &out, roi_arr)?;
            print_json(&report)
        }
        Commands::Get { ip, port, isp_id, module, timeout_ms } => {
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let val = modules::get_module(&mut client, isp_id, &module)?;
            print_json(&val)
        }
        Commands::Set { ip, port, isp_id, module, json: json_str, json_file, wait_frames, timeout_ms } => {
            let raw = match (json_str, json_file) {
                (Some(s), None) => s,
                (None, Some(p)) => std::fs::read_to_string(&p)
                    .with_context(|| format!("读取 patch 文件失败: {}", p.display()))?,
                _ => bail!("必须且只能提供 --json 或 --json-file 之一"),
            };
            let patch: serde_json::Value = serde_json::from_str(&raw).context("解析 JSON patch 失败")?;
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let res = modules::set_module(&mut client, isp_id, &module, &patch, wait_frames)?;
            print_json(&res)
        }
        Commands::ExportCfg { ip, port, isp_id, base, out, timeout_ms } => {
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            let res = cfg::export_cfg(&mut client, isp_id, &base, &out)?;
            print_json(&res)
        }
        Commands::DiffCfg { a, b } => {
            let res = cfg::diff_cfg(&a, &b)?;
            print_json(&res)
        }
        Commands::ReloadCfg { ip, port, isp_id, remote_path, timeout_ms } => {
            let mut client = IspClient::connect(&ip, port, timeout_ms)?;
            client.reload_cfg(isp_id, &remote_path)?;
            print_json(&json!({ "reloaded": remote_path, "isp_id": isp_id }))
        }
        Commands::MockServer { port } => mock::run_mock_server(port),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_to_end_full_module_suite() {
        let port = mock::spawn_mock_server_ephemeral();
        let tmp = std::env::temp_dir().join(format!("novatek_ai_e2e_v1_{}", port));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut client = IspClient::connect("127.0.0.1", port, 3000).unwrap();
        assert_eq!(client.isp_fd, 5);
        assert_eq!(client.magic, "ISPD");
        assert!(!client.size_tables.af.is_empty());

        // Full lossless backup (all 70+ items!)
        let bak = modules::backup_all(&mut client, 0).unwrap();
        assert!(bak.skipped.is_empty(), "skipped: {:?}", bak.skipped);
        assert!(bak.items.len() >= 70, "saved={}", bak.items.len());

        // Read-only hardware histogram
        let h = modules::get_module(&mut client, 0, "histo").unwrap();
        assert_eq!(h["valid"], 1);
        assert_eq!(h["pre_wdr_128"][64], 1000);

        // New AE/AWB/AF/IQ read-modify-write checks
        let r = modules::set_module(&mut client, 0, "iq_lca", &json!({"enable": 1, "manual_param": {"y_out_wt": 24, "c_out_wt": 28}}), 0).unwrap();
        assert_eq!(r["changed_count"], 3);
        let r = modules::set_module(&mut client, 0, "iq_post_sharpen_2", &json!({"enable": 1, "manual_param": {"sharp_str": 60}}), 0).unwrap();
        assert_eq!(r["changed_count"], 2);
        let r = modules::set_module(&mut client, 0, "iq_bnr", &json!({"enable": 1, "manual_param": {"coef_a": 4096}}), 0).unwrap();
        assert_eq!(r["changed_count"], 2);
        let r = modules::set_module(&mut client, 0, "ae_curve_gen_movie", &json!({"iso_max": 12800}), 0).unwrap();
        assert_eq!(r["changed_count"], 1);
        let r = modules::set_module(&mut client, 0, "awb_th", &json!({"y_l": 10, "y_u": 240}), 0).unwrap();
        assert_eq!(r["changed_count"], 2);
        let r = modules::set_module(&mut client, 0, "af_thres", &json!({"thres_rough": 12, "thres_fine": 6}), 0).unwrap();
        assert_eq!(r["changed_count"], 2);
        let _ = modules::set_module(&mut client, 0, "af_retrigger", &json!({"retrigger": 1}), 0).unwrap();

        // Range validation catches out-of-range values from SDK header comments
        assert!(modules::set_module(&mut client, 0, "iq_post_sharpen_2", &json!({"manual_param": {"sharp_str": 999}}), 0).is_err());

        // Deep partial patch into iq_color auto_param[0].c_con
        let c_res = modules::set_module(&mut client, 0, "iq_color", &json!({"auto_param": {"0": {"c_con": 160}}}), 0).unwrap();
        assert_eq!(c_res["changed_count"], 1);

        // Export cfg preserving untouched calibration sections
        let base_cfg = tmp.join("base.cfg");
        let out_cfg = tmp.join("tuned.cfg");
        std::fs::write(
            &base_cfg,
            "[NVT_AE]\r\ncurvegen_movie_iso_max=25600\r\n[NVT_AWB]\r\nth_y=5,245\r\n[NVT_AF]\r\nthres=10,6,3,6\r\n[LCA]\r\nenable=0\r\n[LCA_M]\r\ny_out_wt=32\r\n[POST_SHARPEN_2_M]\r\nsharp_str=42\r\n[BNR_M]\r\ncoef_a=5252\r\n[COLOR_0]\r\nc_con=128\r\n[SHADING]\r\necs_keep=123\r\n",
        ).unwrap();
        let exp = cfg::export_cfg(&mut client, 0, &base_cfg, &out_cfg).unwrap();
        assert!(exp["updated_keys"].as_u64().unwrap() >= 7);
        let txt = std::fs::read_to_string(&out_cfg).unwrap();
        assert!(txt.contains("curvegen_movie_iso_max=12800"));
        assert!(txt.contains("th_y=10,240"));
        assert!(txt.contains("thres=12,6,0,0"));
        assert!(txt.contains("y_out_wt=24"));
        assert!(txt.contains("sharp_str=60"));
        assert!(txt.contains("coef_a=4096"));
        assert!(txt.contains("c_con=160"));
        assert!(txt.contains("[SHADING]\r\necs_keep=123\r\n"));

        let diff = cfg::diff_cfg(&base_cfg, &out_cfg).unwrap();
        assert!(diff["diff_count"].as_u64().unwrap() >= 7);

        // Rollback restores all 70+ items losslessly
        let (restored, skipped) = modules::rollback_from_backup(&mut client, &bak, None).unwrap();
        assert!(skipped.is_empty());
        assert_eq!(restored.len(), bak.items.len());
        assert_eq!(modules::get_module(&mut client, 0, "iq_color").unwrap()["auto_param"][0]["c_con"], 128);
        assert_eq!(modules::get_module(&mut client, 0, "iq_lca").unwrap()["manual_param"]["y_out_wt"], 0);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
