# Novatek-AI-ISPTool

面向 **Novatek NT98533** 平台的 **AI 专用 ISP 在线图像调试工具**（纯 Rust CLI，免 Python / 免 Node.js / 免 MCP，开箱即用）。

通过直接连接板端 `533isp_demon_uclibc`（TCP `8888`）配合 RTSP（`ffmpeg`）抓图与对比，让 Codex / WorkBuddy 等具备视觉能力的 AI 能够像人工工程师一样**边看画面、边查指标、边调参、边对比、随时回滚并导出 `.cfg`**。

## 特性

- **零依赖分发**：Windows 单文件 `Novatek-AI-ISPTool.exe`（约 1.4 MB），Release 压缩包已内置静态 `ffmpeg.exe` 与完整说明文档，解压即可给 AI 使用。
- **完整在线调参覆盖（69 个模块 / 64 个可写）**：
  - ISP 硬件直方图（1）
  - AE 自动曝光（17）
  - AWB 自动白平衡（15）
  - AF 自动对焦（12，可选驱动 `nvt_af.ko`）
  - IQ 画质模块（24，含聚合 `ui` 等级、`iq_lca`、`iq_nr`、`iq_3dnr`、`iq_edge`、`iq_post_sharpen_2`、`iq_wdr`、`iq_defog`、`iq_ccm`、`iq_color`、`iq_gamma`、`iq_tone`、`iq_bnr`、`iq_dne` 等）
- **安全读写闭环**：
  - 每次修改均按板端 `size_tab` 核对结构体尺寸，防止越界损坏内存
  - `backup` 全量 74 项无损备份，`rollback` 支持全量或按模块秒级回滚
  - JSON Patch 局部 Read-Modify-Write，自动按参数范围校验
- **RTSP 为主抓图通道**（天然适配 NVX2 / NVX12 等压缩码流）：
  - 支持单帧与 `--burst N --interval-ms MS` 多帧连拍（量化 AE 闪烁与 3DNR 运动拖影）
  - 自动生成左右并排 + 黄色 ROI 框 + 底部 100% 原始像素局部放大对比图 `compare`
  - 保留纯 Rust HTTP Digest MD5 / Basic 抓图作为备选通道
- **保留格式导出 `.cfg`**：`export-cfg` 仅更新在线调参键，原样保留 `[SHADING]`、`[DPC]`、`[FPN]`、`[COMPANDING]` 等物理标定表；`diff-cfg` 输出差异清单。

## 快速开始

1. 从 [Releases](https://github.com/IoTEgr/Novatek-AI-ISPTool/releases) 下载 `Novatek-AI-ISPTool-v<版本>.zip`（Windows 专用，已内置 `ffmpeg.exe` 与手册，不含 Linux 程序）并解压到任意目录。
2. 确保 NT98533 开发板已上电、RTSP 可访问，且板端已启动 `533isp_demon_uclibc`（默认监听 TCP `8888`）。
3. 把工具路径、设备 IP 与 RTSP 地址发给 Codex / WorkBuddy（提示词模板见包内 `使用说明.txt`），让 AI 先读同目录的 `AI_GUIDE.md` 与 `PARAMS_REFERENCE.md`。

## 常用命令

```bash
# 环境自检（优先使用同目录 ffmpeg.exe，其次 PATH）
Novatek-AI-ISPTool check-env

# 查看所有 69 个模块与概要范围
Novatek-AI-ISPTool list-modules

# 探测板端并全量备份
Novatek-AI-ISPTool probe --ip <设备IP>
Novatek-AI-ISPTool backup --ip <设备IP> --out baseline.json

# RTSP 单帧 / 连拍抓图（密码含 @ 请 URL 编码为 %40）
Novatek-AI-ISPTool snap --rtsp "rtsp://admin:<密码>@<设备IP>:554/live/main" --out shot_00.png
Novatek-AI-ISPTool snap --rtsp "rtsp://admin:<密码>@<设备IP>:554/live/main" --burst 5 --interval-ms 200 --out burst.png

# 读取与小步修改
Novatek-AI-ISPTool get --ip <设备IP> iq_lca
Novatek-AI-ISPTool set --ip <设备IP> iq_lca --json '{"auto_param":{"0":{"c_out_wt":28}}}' --wait-frames 5

# 生成 Before/After 对比图
Novatek-AI-ISPTool compare --before shot_00.png --after shot_01.png --out cmp_01.png

# 回滚与导出 .cfg
Novatek-AI-ISPTool rollback --ip <设备IP> --in baseline.json --modules iq_lca
Novatek-AI-ISPTool export-cfg --ip <设备IP> --base isp_ref.cfg --out isp_tuned.cfg
Novatek-AI-ISPTool diff-cfg --a isp_ref.cfg --b isp_tuned.cfg
```

## 文档

- [AI_GUIDE.md](dist/AI_GUIDE.md)：AI 标准调参闭环与操作守则
- [PARAMS_REFERENCE.md](dist/PARAMS_REFERENCE.md)：全部 69 个模块的参数含义、枚举值、合法范围与调参方向
- [使用说明.txt](dist/使用说明.txt)：30 秒上手与可直接复制的提示词模板

## 从源码构建与打包 Windows 压缩包

```bash
# 单元测试
cargo test

# 本地交叉编译并自动生成 Novatek-AI-ISPTool-v<版本>.zip（仅含 Windows 文件，不含 Linux 程序）
./scripts/package-win.sh

# 如果 dist/Novatek-AI-ISPTool.exe 已编译好，只重新打包：
./scripts/package-win.sh --skip-build
```

推送 `v*` 标签到 GitHub 时，`.github/workflows/build.yml` 会自动构建 Windows（含 `ffmpeg.exe` 打成 `Novatek-AI-ISPTool-v<版本>.zip`）、Linux x64 和 macOS ARM64 产物并发布到 GitHub Releases。

## 已验证与限制

- **已实机验证**：NT98533（`sen_k308p` + `533isp_demon_uclibc` v0.9.6.608）Linux ARM64 版本完成 `probe`（5/5）、`backup`（74/74）、`get`（68/68 可读模块，`af_retrigger` 为只写）、4K `/live/main` 与 `/live/sub --burst 3` 抓图、`ui` 与嵌套结构体 `iq_lca` 的 `set`/`compare`/`rollback`、`export-cfg`/`diff-cfg` 全链路验证。
- **待验证**：Windows 环境下 `Novatek-AI-ISPTool.exe` 与内置 `ffmpeg.exe` 的实机运行仍待验证。
- **物理标定项不在范围内**：镜头暗角 ECS/VIG、坏点 DPC、FPN、24 色卡 CCM 拟合等需在实验室完成，`export-cfg` 会原样保留参考 `.cfg` 中的这些段落。

## 开源许可

- 本项目源码采用 [MIT License](LICENSE)。
- Release 压缩包中附带的 `ffmpeg.exe` 来自 [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) 官方静态构建（`essentials`，GPL v3），包内保留 `ffmpeg-LICENSE.txt`，对应 FFmpeg 源码见 <https://github.com/FFmpeg/FFmpeg>。
