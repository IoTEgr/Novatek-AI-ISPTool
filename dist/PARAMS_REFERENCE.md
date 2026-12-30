# Novatek-AI-ISPTool 参数说明手册（NT98533）

供 AI（Codex / WorkBuddy 等）在无法访问 Novatek SDK 头文件时查询全部 **69 个模块** 的作用、关键字段、枚举含义、合法取值范围和调参方向。

> **通用规则**
> - 修改前先 `get --ip <IP> <模块名>` 查看当前实际值和结构，再用小步 JSON Patch `set`（Read-Modify-Write，工具会自动按 SDK 范围校验）。
> - **Auto/Manual 模式陷阱**：部分 IQ 模块含 `mode` 字段，SDK 中枚举名 `IQ_OP_TYPE_AUTO = 0`、`IQ_OP_TYPE_MANUAL = 1`，但部分头文件注释与之相反。**切勿盲目切换 `mode`**，以 `get` 返回值为准，先确认设备当前实际生效的分支（`auto_param` 按 ISO 16 档插值，或 `manual_param` 单组固定值）。
> - **单位约定**：多数增益/比例以 `100` 或 `128` 或 `256` 为 `1.0x`（下表均已标明）。
> - **物理标定项不在在线调参范围**：`SHADING`（镜头暗角 ECS/VIG）、`DPC`（坏点）、`FPN`、`COMPANDING` 等由实验室完成，`export-cfg` 会原样保留参考 `.cfg` 中的这些段落。

---

## 一、ISP 公共模块（1 个）

| 模块 | 读写 | 作用与关键字段 |
| :--- | :--- | :--- |
| `histo` | 只读 | 硬件亮度直方图统计：`hist_stcs_pre_wdr[128]`（WDR 前）、`hist_stcs_post_wdr[128]`（WDR 后）。结合 `snap` 返回的 `histogram_16` 判断过曝、死黑与逆光分布。 |

---

## 二、IQ 聚合 UI 等级（1 个，最适合快速粗调）

### `ui`（读写）
| 字段 | 范围 | 默认 | 调大效果 / 说明 |
| :--- | :--- | :--- | :--- |
| `brightness_lv` | `0..=200` | `100` | 画面整体变亮（过大易高光过曝、发灰） |
| `contrast_lv` | `0..=200` | `100` | 明暗反差增强（过大暗部死黑、高光裁切） |
| `saturation_lv` | `0..=200` | `100` | 色彩更浓（过大肤色/绿植过饱和、彩噪凸显） |
| `sharpness_lv` | `0..=200` | `100` | 边缘更锐（过大出现白边 halo 与噪点放大） |
| `nr_lv` | `0..=200` | `100` | 2D 空域降噪增强（过大细节涂抹、发糊） |
| `3dnr_lv` | `0..=200` | `100` | 3D 时域降噪增强（过大运动物体拖影/鬼影） |
| `gamma_lv` | `0..=200` | `50` | Gamma 曲线强度偏移 |
| `tone_lv` | `0..=200` | `50` | Tone 暗部提亮/影调强度 |
| `hue_shift` | `0..=360` | `0` | 全局色调相位旋转（度） |
| `night_mode` | `0..=1` | `0` | `0`=彩色白天，`1`=黑白夜视 |
| `ycc_format` | `0..=2` | `0` | `0`=FULL（0~255），`1`=BT601，`2`=BT709（一般保持默认） |
| `image_effect` | `0..=13` | `0` | `0`=OFF，`1`=BW，`2`=SEPIA，`3`=VIVID，`4`=ROCK，`5`=COOLGREEN，`6`=WARMYELLOW，`7`=SKETCH，`8`=COLORPENCIL，`10`=NEGATIVE_DEFOG，`11`=CCID，`12`=THERMAL_RED，`13`=THERMAL_COLOR |

---

## 三、AE 自动曝光模块（17 个）

### 状态与核心控制
| 模块 | 读写 | 作用、枚举与关键字段范围 |
| :--- | :--- | :--- |
| `ae_status` | 只读 | 当前 AE 实时状态：`lv` / `lv_float`（环境照度，越大越亮）、`lum`（当前亮度）、`expect_lum`（目标亮度）、`expotime_us[2]`（快门时间，微秒）、`iso_gain[2]`（ISO，100 起）、`dgain[2]`、`fps_x100`（帧率×100）、`overexp_cnt_permille`（过曝千分比）、`overexp_adj`（过曝压制量）。 |
| `ae_ev` | 读写 | 曝光补偿：`ev` `0..=32`（`16`=EV0；调大变亮，调小变暗）。 |
| `ae_frequency` | 读写 | 抗工频闪烁：`mode`：`0`=50Hz（国内常用），`1`=60Hz，`2`=55Hz。 |
| `ae_meter` | 读写 | 测光模式：`mode`：`0`=中心加权，`1`=点测光，`2`=矩阵，`3`=评价测光，`4`=人脸，`5`=用户自定义，`6`=Smart IR，`7`=ROI，`8`=LA 矩阵。 |
| `ae_manual` | 读写 | 手动/锁定曝光：`mode`：`0`=AUTO，`1`=MANUAL，`2`=LOCK；`manual.expotime`（微秒）、`manual.iso_gain` `100..=3276800`。调参时通常仅用于固定对照，勿长期锁定。 |

### 目标亮度、过曝抑制与收敛
| 模块 | 读写 | 关键字段与范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `ae_expect_lum` | 读写 | `lum_mov` / `lum_photo`: `0..=255`；`tab_ratio_mov[]` / `tab_ratio_photo[]`: `0..=100` | 目标亮度基准（21 档 LV 比例缩放）。调大整体更亮，夜景可适当压低比例防止提太亮噪点爆。 |
| `ae_la_clamp` | 读写 | `tab_normal_h/l[]`: `0..=255`；`tab_shdr_h/l[]`: `0..=1023` | 限制 LA 统计亮度上下限，防止极亮灯珠/极暗阴影拉偏整体曝光。 |
| `ae_overexp` | 读写 | `enable`: `0..=1`；`lum`: `0..=255`；`speed`: `0..=5`；`tab_ratio[]`: `0..=100`；`tab_thr_mov/photo[]`: `0..=255`；`tab_maxcnt/mincnt[]`: `0..=1023` | 过曝抑制。`lum` 越低越积极压高光；`tab_ratio[]` 越大抑制越强；过强会导致逆光人脸发黑。 |
| `ae_convergence` | 读写 | `skip_frame`: `0..=10`；`speed`: `0..=128`；`freeze_cyc`: `0..=100`；`freeze_thr`: `0..=1000`；`slowshoot_range/thr`: `0..=100`；`stable_counter`: `0..=100` | 收敛速度与防抖。`speed` 太大易亮度震荡/闪烁，`skip_frame` 过大响应迟钝。 |

### 曝光曲线、测光权重与边界
| 模块 | 读写 | 关键字段与范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `ae_curve_gen_movie` | 读写 | `node_num`: `2..=12`；`node[].iso`: `100..=3276800`；`iso_max`: `100..=3276800`；`iso_calcoef`: `0..=1023`；`hdr_ratio[]`: `0..=16`；`ext_fps[].sensor_fps/extend_fps`: `100..=6000`；`isp_gain_thres`: `100..=3276800` | 视频曝光曲线节点（控制快门上限、最大 ISO、自动降帧）。限制夜间运动拖影可收紧最大快门（如 20000~33333 us）；压低 `iso_max` 可控噪但暗部变暗。 |
| `ae_curve_gen_photo` | 读写 | `node_num`: `2..=12`；`node[].iso`: `100..=3276800`；`iso_max`: `100..=3276800` | 抓拍曝光曲线节点。 |
| `ae_meter_win` | 读写 | `matrix[64]`: `0..=1023` | 8×8 区域测光权重（中心数值大=偏重中心测光，全一致=平均测光）。 |
| `ae_lum_gamma` | 读写 | `gamma[65]`: `0..=1023` | AE 统计使用的 65 点亮度 Gamma 映射曲线。 |
| `ae_shdr` | 读写 | `expy_le`: `0..=255`；`tab_ratio_le[]`: `0..=100` | SHDR 长短帧目标亮度与比例（仅多帧 HDR 机型生效）。 |
| `ae_smart_ir` | 读写 | `center` / `around` / `other` 权重 | 夜视红外防近景人脸/中心过曝。中心过曝时提高 `center` 权重。 |
| `ae_expt_bound` | 读写 | `l` / `h`（单位：us） | 曝光时间硬上下限。 |
| `ae_gain_bound` | 读写 | `l` / `h`（ISO gain） | 增益硬上下限。 |

---

## 四、AWB 自动白平衡模块（15 个）

| 模块 | 读写 | 作用、枚举与关键字段范围 |
| :--- | :--- | :--- |
| `awb_status` | 只读 | 当前 R/G/B 增益（`cur_r_gain`/`cur_g_gain`/`cur_b_gain`）、色温（`cur_ct`，K）、`cur_cx`、`mode`。 |
| `awb_scene` | 读写 | 场景模式：`0`=AUTO，`1`=DAYLIGHT，`2`=CLOUDY，`3`=TUNGSTEN，`4`=SUNSET，`5~9`=CUSTOMER1~5，`10`=NIGHT_MODE，`11`=MGAIN（手动增益）。 |
| `awb_ratio` | 读写 | 自动白平衡 R/B 偏移比例：`r`/`b` `50..=400`（`100`=默认）。偏青绿/冷可微增 `r` 或减 `b`；偏暖黄可微减 `r` 或增 `b`。 |
| `awb_ca_th` | 读写 | CA 统计阈值（`enable`: `0..=1`，R/G/B/P 边界），用于过滤极端彩色像素干扰。 |
| `awb_th` | 读写 | 白区判定阈值（Y/RPB/RSB/R2G/B2G/RMB 边界），决定哪些像素被当成“白/灰点”参与统计。 |
| `awb_lv` | 读写 | 室内/室外/夜景色温统计切换 LV 阈值（`night_l/h`、`in_l/h`、`out_l/h`）。 |
| `awb_ct_weight` | 读写 | 6 档色温权重表（室内/室外/夜景），某色温光源下总是偏色可调对应权重。 |
| `awb_target` | 读写 | 6 档色温目标值（`rg_ratio`/`bg_ratio`: `0..=2048`），微调不同色温下的暖/冷倾向。 |
| `awb_ct_info` | 读写 | 6 档色温标定点增益表（一般基于色温箱标定，无必要勿大改）。 |
| `awb_mwb_gain` | 读写 | 12 档手动白平衡预设增益表（对应 `awb_scene` 预设）。 |
| `awb_converge` | 读写 | 收敛参数：`skip_frame`: `0..=10`、`speed`: `0..=128`。过大易色温来回飘。 |
| `awb_expand_block` | 读写 | 4 组扩展/排除色块：`mode`: `0`=OFF，`1`=ADD（纳入白区），`2`=REMOVE（排除大面积绿植/墙面等干扰色）。 |
| `awb_luma_weight` | 读写 | 8 档亮度权重表（`en`: `0..=1`），用于降低过暗/过亮区域对白平衡的误导。 |
| `awb_gray_world` | 读写 | 灰世界兜底开关：`enable`: `0..=1`。 |
| `awb_manual` | 读写 | 手动白平衡：`en`: `0..=1`，R/G/B gain `1..=2047`（仅固定光源标定/排查用）。 |

---

## 五、AF 自动对焦模块（12 个，可选驱动 `nvt_af.ko`）

> 定焦机型可能无 `nvt_af.ko`，此时 `probe` 会报告 `af_available: false`，不影响其余模块。

| 模块 | 读写 | 作用、枚举与关键字段范围 |
| :--- | :--- | :--- |
| `af_exec_status` | 只读 | AF 执行状态（忙/完成/失败等）。 |
| `af_va_sta` | 只读 | 8×8 区域 VA 清晰度评价值，越高通常越清晰（对焦峰）。 |
| `af_enable` | 读写 | `func_en`: `0..=1`（总开关）。 |
| `af_alg_method` | 读写 | 搜索算法：`0`=爬山法（Hill Climb），`1`=二次拟合，`2`=混合，`3`=全搜索，`4`=往返搜索。 |
| `af_shot_mode` | 读写 | 对焦模式：`0`=单次（SINGLE），`1`=连续（CONTINUOUS）。 |
| `af_search_dir` | 读写 | 初始搜索方向：`0`=向长焦（2TELE），`1`=向广角（2WIDE）。 |
| `af_skip_frame` | 读写 | 步进后等待清晰的跳帧数。 |
| `af_thres` | 读写 | 粗搜/精搜/终止/重触发阈值（`thres_*`）。 |
| `af_step_size` | 读写 | 粗搜/精搜/终止马达步长（`step_*`）。 |
| `af_max_count` | 读写 | 单次对焦最大搜索步数。 |
| `af_win_weight` | 读写 | 8×8 对焦窗口权重 `wei[8][8]`（`u8`）。 |
| `af_retrigger` | **只写** | 写入 `retrigger: 1` 触发一次重新对焦（不进入 `backup`）。 |

---

## 六、IQ 画质模块（24 个，含 `ui`）

### 1. 黑电平、去马赛克与紫边
| 模块 | 读写 | 关键字段与合法范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `iq_ob` | 读写 | `enable`: `0..=1`；`cofs/cofs_1/cofs_2[]`: `0..=4095`；`avg_gain`: `0..=64` | 黑电平（OB）。过高暗部发灰泛紫/绿，过低暗部死黑截断。一般按 Sensor 标定值保留。 |
| `iq_cfa` | 读写 | `edge_dth/edge_dth2/freq_th`: `0..=4095`；`fcs_weight`: `0..=255`；`fcs_strength[]`: `0..=15` | 去马赛克与伪彩抑制（FCS）。出现细密摩尔纹/红蓝伪彩时适度增大 `fcs_weight`/`fcs_strength`（过高会让彩色细线褪色）。 |
| `iq_pfr` | 读写 | `enable`: `0..=1`；`pfr_strength`: `0..=255`；`luma_th`: `0..=1023`；`luma_lut[]`: `0..=255`；`set0~3_color_u/v`: `0..=255` | 紫边抑制。逆光树枝/窗框高反差紫边明显时调大 `pfr_strength`（过高会令紫色物体去色）。 |

### 2. 降噪（2DNR / LCA / 3DNR / AI BNR）
| 模块 | 读写 | 关键字段与合法范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `iq_nr` | 读写 | `outl_ord_protect_th`: `0..=1023`；`outl_ord_blend_w`: `0..=255`；`outl_avg_mode`: `0..=1`；`outl_bright/dark_th[]`: `0..=4095`；`gbal_diff_th_str/edge_protect_th/str_luma_low_bnd/edge_luma_low_bnd`: `0..=4095`；`filter_th_b[]/lut_b[]`: `0..=1023`；`filter_clamp_th[]`: `0..=4095`；`filter_clamp_mul[]`: `0..=255`；`dbcs_step_y/c`: `0..=3` | Bayer/空域 2D 降噪（去亮点/黑点 Outlier、G 平衡、空域滤波、色斑 DBCS）。`filter_th_b`/`lut_b` 越大越干净但更糊。 |
| `iq_lca` | 读写 | `enable`: `0..=1`；`y_out_wt`/`c_out_wt`: `0..=32`；`y_lpf_strength`: `0..=16`；`y_filter_level[]`/`c_filter_level[]`: `0..=255`；`y/c_coring_*_clamp[]`: `0..=255`；`y/c_coring_*_gain[]`: `0..=32`；`y/c_coring_*_cutoff[]`: `0..=63`；`y/c_center_ref_w[]`: `0..=63`；`y_restore_*_w[]`: `0..=255`；`si_edge_th[]`: `0..=131071`；`mi_edge_th_l/h[]`: `0..=255`；`y_dith_*[]`: `0..=15` | **压制高 ISO 彩噪与低频噪斑的核心模块**。优先调 `c_out_wt`（彩噪输出权重，越大彩噪越少，过高大色块泛灰/溢色）和 `y_out_wt`（亮噪权重）。 |
| `iq_3dnr` | 读写 | `enable`: `0..=1`；`snr_str[]`/`tnr_str[]`: `0..=255`；`luma_3d_lut[]`/`chroma_3d_lut[]`: `0..=127`；`luma_3d_rto[]`/`chroma_3d_rto[]`: `0..=255`；`sad_penalty[]`: `0..=1023`；`sad_base/coefb/std[]`: `0..=16383`；`sad_coefa[]`/`fth[]`/`mv_th`: `0..=63`；`tf0_y_str[]/c_str[]`: `0..=128`；`tf0_blur_str/estr/uv_ratio[]`: `0..=255`；`pf_str/switch_th/switch_rto/mix_ratio/pre_filter_str/rto/freq_wet/luma_wet/luma_comp_str/motion_sat_ratio/dc_ratio0/1`: `0..=255`；`snr_base_th/tnr_base_th/blur_eth`: `0..=65535`；`luma_residue_th[]/chroma_residue_th`: `0..=15`；`ds_th`: `0..=31`；`cost_blend/detail_penalty`: `0..=15`；`probability`: `0..=8`；`fcvg_start_point/step_size`: `0..=4`；`cshk_th[]`: `0..=1023`；`cshk_val[]`: `0..=7` | 3D 时域降噪。`tnr_str` 越大静止画面越干净但**运动拖影/鬼影越重**（调完务必用 `--burst 5` 连拍和人眼复核运动拖影）；`snr_str` 控制帧内空域降噪。 |
| `iq_3dnr_misc` | 读写 | `md_roi` / `mc_roi` / `roi_mv_th` / `ds_th_roi` | 3DNR 运动检测 ROI 杂项阈值。 |
| `iq_bnr` | 读写 | `enable` / `mo_adj_enable`: `0..=1`；`reduce_ratio`: `0..=128` | AI ISP Bayer 降噪（仅启用 AI ISP 管线的机型生效）。 |

### 3. 动态范围、影调与对比度
| 模块 | 读写 | 关键字段与合法范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `iq_gamma` | 读写 | `enable`: `0..=1`；`manual_lut/r/b[129]`: `0..=1023`；`auto_set0~4_level`: `0..=100`；`auto_set0~4_lut[129]`: `0..=1023`；`lv`: `0..=20`；`gamma_level`: `0..=100` | 全局亮度 Gamma 曲线（129 点 LUT，横轴输入，纵轴输出；暗区抬高=提暗部但易发灰）。 |
| `iq_tone` | 读写 | `enable`: `0..=1`；`tone_in_yv_blend_lut[]`: `0..=63`；`manual_lut_left[65]/right[17]`: `0..=4095`；`auto_set0~4_level`: `0..=100`；`auto_set0~4_lut_left/right`: `0..=4095`；`lv`: `0..=20`；`tone_level`: `0..=100` | Tone 色调映射曲线，用于改善明暗层次过渡。 |
| `iq_ycurve` | 读写 | `enable`: `0..=1`；`ycurve_lut[129]`: `0..=255` | 后级 Y 亮度曲线（129 点），常用于压黑位增强通透感（S 型曲线）。 |
| `iq_contrast` | 读写 | `enable`/`lce_enable`: `0..=1`；`y_con`: `0..=255`；`lce_subimg_size_h/v`: `5..=32`；`lce_lum_wt_lut[]`: `0..=191` | 全局对比度（`y_con`）和局部对比度增强（LCE）。提高 `y_con` 可去灰提反差；开启 LCE 提升纹理立体感。 |
| `iq_wdr` | 读写 | `enable`: `0..=1`；`subimg_size_h/v`: `8..=48`；`max_gain`/`min_gain`: `1..=255`；`halo_ratio/slope/fbc_ratio`: `0..=255`；`gain_protect_str`: `0..=256`；`lut_left/right[]`: `0..=4095`；`strength`/`level`/`strength_min`/`strength_max`: `0..=255` | 数字宽动态（WDR）。逆光暗部死黑时适度提高 `strength`/`level`（过高暗部噪点激增且画面发平、发灰、出现光晕 halo）。 |
| `iq_wdr_enh` | 读写 | `enable`: `0..=1`；`enh_ratio[17]`: `128..=1023` | 按 ISO 缩放 WDR 增强强度（17 档 ISO）。 |
| `iq_defog` | 读写 | `enable`: `0..=1`；`outbld_wt`: `0..=255` | 去雾/去灰（画面整体雾蒙蒙时适度开启并调 `outbld_wt`，过高暗部死黑）。 |
| `iq_shdr` | 读写 | `nrs_enable`/`auto_ev_enable`: `0..=1`；`fusion_*_knee`: `0..=4095`；`fusion_*_range`: `16..=4095`；`fusion_lum_th`: `0..=255`；`fusion_diff_w[]`: `0..=16`；`fcurve_yv_w`: `0..=8`；`fcurve_y_w_lut[]`: `0..=255`；`fcurve_left/right/end_lut[]`: `0..=1048575`；`nrs_diff_th/nrs_s_str[]`: `0..=1023`；`nrs_clamp_dlt`: `0..=4095`；`nrs_clamp_mul`: `0..=255` | 多帧 SHDR 融合与鬼影抑制（仅 SHDR 传感器模式生效）。 |

### 4. 锐化与细节增强
| 模块 | 读写 | 关键字段与合法范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `iq_edge` | 读写 | `enable`: `0..=1`；`edge_enh_p`/`edge_enh_n`: `0..=1023`；`str_flat`: `0..=64`；`str_edge`: **`64..=255`**；`blending_th/blending_low_luma_w/blending_high_luma_w/th_overshoot/th_undershoot/edge_map_lut[]/es_map_lut[]/edge_tab[]`: `0..=255`；`reduce_ratio`: `0..=128`；`th_flat_low/high`/`th_edge_low/high`/`edge_ethr_low/high`/`es_ethr_low/high`: `0..=1023`；`thin_freq/robust_freq/wt_low/wt_high/dir_eng_blend_w`: `0..=16`；`dir_low_bound`: `0..=4095`；`edge_etab_low/high`/`es_etab_low/high`: `0..=6`；`overshoot_str/undershoot_str`: `0..=32767`；`motion_str[]`: `0..=15` | 主锐化与边缘增强。`edge_enh_p`（白边增强）和 `edge_enh_n`（黑边增强）增大可显著变锐，过大出现白边 halo；想让墙面平滑但边缘锐利，压低 `str_flat`、保住 `str_edge`。 |
| `iq_post_sharpen_2` | 读写 | `enable`: `0..=1`；`sharp_str`/`bright_halo_clip`/`dark_halo_clip`: `0..=128`；`noise_level/noise_curve[]/edge_weight_th/edge_weight_gain/flat_region_str/edge_region_str/motion_edge_w_str/tarnsition_edge_w_str/static_edge_w_str/coring_th/blend_inv_gamma`: `0..=255`；`th_flat/th_edge`: `0..=2047` | **3DNR 之后的后级锐化**（用来把 3DNR 抹掉的细纹理拉回来）。`sharp_str` 增强锐度；`bright_halo_clip`/`dark_halo_clip` 越小越狠地压制黑白光晕（注意 SDK 拼写为 `tarnsition_edge_w_str`）。 |
| `iq_dne` | 读写 | `enable`/`le_enable`: `0..=1`；`effect`: `0..=15`；`reduce_ratio`: `0..=128`；`motion_value_s/t/m`/`ee_str_s`/`blend_gain_s/t/m`/`blend_gain_lut[]`: `0..=255`；`blend_thr_lut[]/le_lut_l[]/le_lut_r[]`: `0..=4095` | AI ISP DNE 细节增强（仅启用 AI ISP 管线的机型生效）。 |

### 5. 色彩与平滑过渡
| 模块 | 读写 | 关键字段与合法范围 | 作用与调参方向 |
| :--- | :--- | :--- | :--- |
| `iq_ccm` | 读写 | `coef[9]`: `-1024..=1023`（`256`=1.0x，行和通常保持 256）；`hue_tab[]`: `0..=255`；`sat_tab[]`/`int_tab[]`: `-128..=127`；`ct`: `1000..=12000` | 颜色校正矩阵（3×3）及 24 色相/饱和度/亮度微调表。大幅改 `coef` 易导致整体偏色或彩噪翻倍，无 24 色卡慎改。 |
| `iq_color` | 读写 | `enable`: `0..=1`；`c_con`: `0..=255`（`128`=1.0x）；`fstab[]`/`fdtab[]`/`vdet_div`: `0..=255`；`cconlut[]`: `0..=1023` | 全局饱和度 `c_con` 及亮度相关的色彩抑制表。暗部或高光发脏/彩噪重时可下调对应 `cconlut[]` 区间。 |
| `iq_cst` | 读写 | `y_ofs`: `-128..=127`；`cb_ofs`/`cr_ofs`: `0..=255`；`cstp_ratio`: `0..=8` | YUV 色彩空间转换偏移（一般保持默认）。 |
| `iq_smooth` | 读写 | `ecs_smooth_factor`/`vig_smooth_factor`/`edge_smooth_factor_dec`/`edge_smooth_factor_inc`/`wdr_smooth_factor`/`defog_smooth_factor`: `0..=255`（`0`=关闭平滑） | 场景/光照切换时各模块参数过渡平滑系数，数值越大变化越柔和、越慢。 |

---

## 七、常见画质症状 → 推荐微调顺序

1. **画面发灰 / 不通透**：`iq_defog`（小幅开或调 `outbld_wt`）→ `iq_contrast.y_con` → `ui.contrast_lv` → `iq_wdr`（若过度提亮导致发灰则适当降低）。
2. **高 ISO 彩噪明显**：`iq_lca.c_out_wt`（最有效）→ `iq_color.cconlut`（压暗部饱和）→ `iq_3dnr`（配合连拍测拖影）。
3. **细节发糊 / 涂抹感重**：降 `ui.nr_lv` / `ui.3dnr_lv` → 适度提 `iq_post_sharpen_2.sharp_str` 或 `iq_edge.edge_enh_p/n`（注意 `bright_halo_clip` 防白边）。
4. **过曝 / 灯珠死白 / 逆光人脸黑**：`ae_ev` → `ae_overexp` → `ae_la_clamp` → `iq_wdr`。
5. **偏色 / 室内外色温不准**：先看 `awb_status` → `awb_ratio`（快速微调）→ `awb_target` / `awb_ct_weight` / `awb_expand_block`。
6. **运动拖影 / 闪烁**：`ae_curve_gen_movie` 收紧最大快门、`ae_frequency` 检查 50Hz/60Hz、降 `iq_3dnr.tnr_str`（用 `--burst 5 --interval-ms 200` 量化验证）。
