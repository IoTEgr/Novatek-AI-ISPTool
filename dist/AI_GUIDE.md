# Novatek-AI-ISPTool v1.0.0 使用手册（NT98533 AI 专用 ISP 调试工具）

这是一个**零配置、纯 CLI、免 Python / 免 Node / 免 MCP** 的 Novatek NT98533 在线图像调试工具。
覆盖 **ISP 硬件直方图 + AE 17 项 + AWB 15 项 + AF 12 项 + IQ 24 项** 全部实用在线调参模块，
所有参数范围与 ARM32 二进制布局均直接源自 SDK 头文件并经过目标板交叉编译器校验。

前提：目标开发板已上电并运行 `533isp_demon_uclibc`（默认监听 TCP `8888` 端口）。

## 一、抓图通道（以 RTSP 为主，自动适配 NVX2/NVX12）

1. **自检 `ffmpeg` 环境**
   
   ```bash
   Novatek-AI-ISPTool check-env
   ```
   
   工具会优先使用**与可执行文件同目录**的 `ffmpeg(.exe)`，其次查找系统 `PATH`。

2. **主通道：RTSP 单帧抓图**
   
   ```bash
   Novatek-AI-ISPTool snap --rtsp "rtsp://admin:<密码>@<设备IP>:554/live/main" --out shot_00.png
   ```
   
   （本工程默认主码流为 `/live/main`、子码流为 `/live/sub`；若密码包含 `@` 等特殊字符，请进行 URL 编码，例如 `@` 写作 `%40`。）
   返回 PNG 路径及全套客观指标：
   `mean_luma`, `std_luma`, `p05_luma`, `p50_luma`, `p95_luma`, `clipped_white_pct`,
   `crushed_black_pct`, `histogram_16`, `noise_sigma`, `sharpness_score`,
   `mean_r/g/b`, `rg_ratio`, `bg_ratio`, `mean_saturation`, `grid_luma_3x3`。

3. **主通道：RTSP 多帧连拍（测 3DNR 拖影与 AE 闪烁）**
   
   ```bash
   Novatek-AI-ISPTool snap --rtsp "rtsp://admin:<密码>@<设备IP>:554/live/main" --burst 5 --interval-ms 200 --out burst.png
   ```
   
   输出横向多帧拼图 `burst.png` 及单帧 `burst_f0.png..`，并返回 `burst.luma_flicker_std`（AE 闪烁）、`burst.frame_diff_mean` / `burst.frame_diff_p99`（运动/拖影幅度）。

4. **备选通道：网页端 HTTP JPEG/PNG 抓图（免 ffmpeg，支持 Digest MD5 / Basic）**
   
   ```bash
   Novatek-AI-ISPTool snap --ip <设备IP> --web-user admin --web-pass <密码> --out shot_00.png
   # 或指定完整 URL:
   Novatek-AI-ISPTool snap --snap-url "http://admin:<密码>@<设备IP>/action/snap?cam=0&stream=0" --out shot_00.png
   ```

## 二、标准调参闭环（严格按顺序执行）

1. **探测设备**：`Novatek-AI-ISPTool probe --ip <设备IP>`
2. **全量备份（必做！）**：`Novatek-AI-ISPTool backup --ip <设备IP> --out baseline.json`
3. **抓基准图**：`Novatek-AI-ISPTool snap --rtsp "<RTSP>" --out shot_00.png`
4. **查看模块与当前值**：
   - `Novatek-AI-ISPTool list-modules`
   - `Novatek-AI-ISPTool get --ip <设备IP> <模块名>`
   - **参数含义、枚举值、合法范围与调参方向**：先读同目录 `PARAMS_REFERENCE.md`，不要靠猜字段含义。
5. **小步局部 Patch 修改（Read-Modify-Write，自动按 SDK 范围校验）**：
   
   ```bash
   Novatek-AI-ISPTool set --ip <设备IP> ui --json '{"brightness_lv":108,"contrast_lv":115}' --wait-frames 5
   Novatek-AI-ISPTool set --ip <设备IP> iq_lca --json '{"manual_param":{"c_out_wt":28,"y_out_wt":24}}' --wait-frames 5
   Novatek-AI-ISPTool set --ip <设备IP> iq_color --json '{"auto_param":{"0":{"c_con":145}}}' --wait-frames 5
   ```
6. **抓图并生成 Before/After 对比图**：
   
   ```bash
   Novatek-AI-ISPTool snap --rtsp "<RTSP>" --out shot_01.png
   Novatek-AI-ISPTool compare --before shot_00.png --after shot_01.png --out cmp_01.png
   ```
   
   **务必用视觉能力打开 `cmp_01.png` 亲眼检查**（上排整图左右并排 + 黄框标记 ROI，下排 100% 原始像素局部放大左右并排）。
7. **变差立即回滚**：
   
   ```bash
   Novatek-AI-ISPTool rollback --ip <设备IP> --in baseline.json
   Novatek-AI-ISPTool rollback --ip <设备IP> --in baseline.json --modules iq_edge,iq_lca
   ```
8. **导出标准 `.cfg` 并核对差异**：
   
   ```bash
   Novatek-AI-ISPTool export-cfg --ip <设备IP> --base <参考.cfg> --out tuned.cfg
   Novatek-AI-ISPTool diff-cfg --a <参考.cfg> --b tuned.cfg
   ```

## 三、场景 → 模块速查表（按推荐顺序）

| 问题/目标             | 优先模块                                                                                                                                                                                |
|:----------------- |:----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 整体明暗/过曝/死黑/拖影快门上限 | `ae_status`, `histo`, `ae_ev`, `ae_expect_lum`, `ae_overexp`, `ae_curve_gen_movie`, `ae_meter_win`, `ae_la_clamp`, `ae_lum_gamma`, `ae_expt_bound`, `ae_gain_bound`, `ae_frequency` |
| 夜视红外中心过曝          | `ae_smart_ir`                                                                                                                                                                       |
| 明显偏色/低照度色温跑偏      | `awb_status`, `awb_ratio`, `awb_scene`, `awb_th`, `awb_lv`, `awb_ct_weight`, `awb_ct_info`, `awb_luma_weight`, `awb_expand_block`, `awb_gray_world`, `awb_manual`                   |
| 画面发灰/动态范围/逆光      | `iq_defog`, `iq_wdr`, `iq_wdr_enh`, `iq_shdr`, `ae_shdr`, `iq_contrast`, `iq_gamma`, `iq_tone`, `iq_ycurve`                                                                         |
| 亮噪/彩噪/涂抹/色块       | `ui` (`nr_lv`/`3dnr_lv`), `iq_lca`（压高 ISO 彩噪核心）, `iq_nr`, `iq_3dnr`, `iq_3dnr_misc`, `iq_bnr`（AI ISP）                                                                               |
| 伪彩/摩尔纹/紫边         | `iq_cfa` (`fcs_weight`/`fcs_strength`), `iq_pfr`                                                                                                                                    |
| 清晰度/锐化/白边 halo    | `ui` (`sharpness_lv`), `iq_edge`, `iq_post_sharpen_2`（3DNR 后级锐化）, `iq_dne`（AI ISP 增强）                                                                                               |
| 色彩饱和度/色相/风格       | `ui` (`saturation_lv`), `iq_color`, `iq_ccm`, `iq_cst`                                                                                                                              |
| 自动对焦（变焦机型）        | `af_exec_status`, `af_va_sta`, `af_enable`, `af_alg_method`, `af_shot_mode`, `af_thres`, `af_step_size`, `af_win_weight`, `af_retrigger`                                            |
| 场景切换参数平滑          | `iq_smooth`                                                                                                                                                                         |

## 四、安全守则

- 每次连接新设备先执行 `probe` + `backup`，没有备份不要批量改参。
- 每次只调 **1~2 个关联参数**，等 `--wait-frames 3~8` 收敛后再抓图对比。
- 不要盲目切换 `mode`（部分 SDK `mode=0` 使用 `auto_param` 按 ISO 插值，`mode=1` 使用 `manual_param`），以 `get` 返回值为准，优先改当前生效的一组。
- `[SHADING]`、`[DPC]`、`[FPN]`、`[COMPANDING]` 等物理标定表不在在线调参范围，`export-cfg` 会原样保留它们不动。
