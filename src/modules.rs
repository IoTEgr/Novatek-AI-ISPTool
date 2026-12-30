use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::mem::size_of;

use crate::protocol::*;
use crate::sdk_gen::*;
use crate::structs::*;

#[derive(Debug, Clone, Serialize)]
pub struct ModuleMeta {
    pub name: &'static str,
    pub group: &'static str,
    pub writable: bool,
    pub description: &'static str,
    pub key_ranges: &'static str,
}

pub const MODULES: &[ModuleMeta] = &[
    // ISP Common
    ModuleMeta { name: "histo", group: "ISP", writable: false, description: "硬件直方图统计（WDR 前/后 128-bin 及 16-bin 摘要）", key_ranges: "只读" },
    // UI
    ModuleMeta { name: "ui", group: "IQ", writable: true, description: "聚合 IQ UI 等级（亮度/对比度/饱和度/锐度/2DNR/3DNR/Tone/Gamma/色调/夜视/特效）", key_ranges: "levels: 0..=200 (100=默认), hue_shift: 0..=360, night_mode: 0..=1, ycc_format: 0..=2" },
    // AE (15)
    ModuleMeta { name: "ae_status", group: "AE", writable: false, description: "AE 实时状态（LV/EV/当前亮度/目标亮度/快门us/ISO/过曝占比/FPS/增益）", key_ranges: "只读" },
    ModuleMeta { name: "ae_ev", group: "AE", writable: true, description: "AE 曝光补偿偏移", key_ranges: "ev: 0..=32 (16=EV0)" },
    ModuleMeta { name: "ae_frequency", group: "AE", writable: true, description: "抗频闪频率（50Hz/60Hz/Auto）", key_ranges: "mode: 0..=3" },
    ModuleMeta { name: "ae_meter", group: "AE", writable: true, description: "AE 测光模式", key_ranges: "mode: 0..=7" },
    ModuleMeta { name: "ae_expect_lum", group: "AE", writable: true, description: "AE 目标亮度与 21 档 LV 比例表", key_ranges: "lum_mov/lum_photo: 0..=255, tab_ratio_*: 0..=100" },
    ModuleMeta { name: "ae_la_clamp", group: "AE", writable: true, description: "AE LA 钳位上下限（normal / shdr）", key_ranges: "normal: 0..=255, shdr: 0..=1023" },
    ModuleMeta { name: "ae_overexp", group: "AE", writable: true, description: "AE 过曝抑制", key_ranges: "enable: 0..=1, lum: 0..=255, speed: 0..=5" },
    ModuleMeta { name: "ae_convergence", group: "AE", writable: true, description: "AE 收敛速度与容差", key_ranges: "skip_frame: 0..=10, speed: 0..=128" },
    ModuleMeta { name: "ae_curve_gen_movie", group: "AE", writable: true, description: "录像曝光曲线节点（快门上限/最大增益/自动降帧）", key_ranges: "node_num: 2..=12, iso_max: 100..=3276800, hdr_ratio: 0..=16" },
    ModuleMeta { name: "ae_curve_gen_photo", group: "AE", writable: true, description: "拍照曝光曲线节点", key_ranges: "node_num: 2..=12, iso_max: 100..=3276800" },
    ModuleMeta { name: "ae_meter_win", group: "AE", writable: true, description: "8x8 测光权重矩阵", key_ranges: "matrix[64]: 0..=1023" },
    ModuleMeta { name: "ae_lum_gamma", group: "AE", writable: true, description: "AE 亮度 Gamma 曲线（65 点）", key_ranges: "gamma[65]: 0..=1023" },
    ModuleMeta { name: "ae_shdr", group: "AE", writable: true, description: "AE SHDR 长短帧目标亮度与比例", key_ranges: "expy_le: 0..=255, tab_ratio_le: 0..=100" },
    ModuleMeta { name: "ae_smart_ir", group: "AE", writable: true, description: "Smart IR 防红外过曝权重", key_ranges: "center/around/other" },
    ModuleMeta { name: "ae_expt_bound", group: "AE", writable: true, description: "曝光时间上下限（us）", key_ranges: "l/h: us" },
    ModuleMeta { name: "ae_gain_bound", group: "AE", writable: true, description: "增益上下限", key_ranges: "l/h: gain" },
    ModuleMeta { name: "ae_manual", group: "AE", writable: true, description: "AE 自动/手动曝光控制", key_ranges: "mode: 0=AUTO/1=MANUAL/2=LOCK, iso_gain: 100..=3276800" },
    // AWB (15)
    ModuleMeta { name: "awb_status", group: "AWB", writable: false, description: "AWB 实时状态（R/G/B gain、当前色温 CT、AWB 模式）", key_ranges: "只读" },
    ModuleMeta { name: "awb_scene", group: "AWB", writable: true, description: "AWB 场景模式", key_ranges: "scene: 0=AUTO..11=MGAIN" },
    ModuleMeta { name: "awb_ratio", group: "AWB", writable: true, description: "AWB R/B 偏移比例", key_ranges: "r/b: 50..=400 (100=默认)" },
    ModuleMeta { name: "awb_ca_th", group: "AWB", writable: true, description: "AWB CA 统计阈值", key_ranges: "enable: 0..=1, g/r/b/p bounds" },
    ModuleMeta { name: "awb_th", group: "AWB", writable: true, description: "AWB 白区阈值（Y/RPB/RSB/R2G/B2G/RMB）", key_ranges: "signed int bounds" },
    ModuleMeta { name: "awb_lv", group: "AWB", writable: true, description: "AWB 室内外/夜景 LV 切换阈值", key_ranges: "night_l/h, in_l/h, out_l/h" },
    ModuleMeta { name: "awb_ct_weight", group: "AWB", writable: true, description: "AWB 6 档色温权重表（室内/室外/夜景）", key_ranges: "len=6" },
    ModuleMeta { name: "awb_target", group: "AWB", writable: true, description: "AWB 6 档色温目标表", key_ranges: "rg_ratio/bg_ratio: 0..=2048" },
    ModuleMeta { name: "awb_ct_info", group: "AWB", writable: true, description: "AWB 6 档色温标定点增益表", key_ranges: "len=6" },
    ModuleMeta { name: "awb_mwb_gain", group: "AWB", writable: true, description: "AWB 12 档手动白平衡预设表", key_ranges: "len=12" },
    ModuleMeta { name: "awb_converge", group: "AWB", writable: true, description: "AWB 收敛速度与容差", key_ranges: "skip_frame: 0..=10, speed: 0..=128" },
    ModuleMeta { name: "awb_expand_block", group: "AWB", writable: true, description: "AWB 4 组扩展/排除色块", key_ranges: "mode: 0=OFF/1=ADD/2=REMOVE" },
    ModuleMeta { name: "awb_luma_weight", group: "AWB", writable: true, description: "AWB 8 档亮度权重表", key_ranges: "en: 0..=1, len=8" },
    ModuleMeta { name: "awb_gray_world", group: "AWB", writable: true, description: "AWB 灰世界开关", key_ranges: "enable: 0..=1" },
    ModuleMeta { name: "awb_manual", group: "AWB", writable: true, description: "手动白平衡开关与 R/G/B gain", key_ranges: "en: 0..=1, gain: 1..=2047" },
    // AF (可选：nvt_af.ko 加载时可用)
    ModuleMeta { name: "af_exec_status", group: "AF", writable: false, description: "AF 执行状态（可选驱动）", key_ranges: "只读" },
    ModuleMeta { name: "af_va_sta", group: "AF", writable: false, description: "AF 8x8 VA 清晰度统计（可选驱动）", key_ranges: "只读" },
    ModuleMeta { name: "af_enable", group: "AF", writable: true, description: "AF 开关", key_ranges: "func_en: 0..=1" },
    ModuleMeta { name: "af_alg_method", group: "AF", writable: true, description: "AF 搜索算法", key_ranges: "alg_method: 0..=4" },
    ModuleMeta { name: "af_shot_mode", group: "AF", writable: true, description: "AF 单次/连续模式", key_ranges: "shot_mode: 0..=1" },
    ModuleMeta { name: "af_search_dir", group: "AF", writable: true, description: "AF 搜索方向", key_ranges: "search_dir: 0..=1" },
    ModuleMeta { name: "af_skip_frame", group: "AF", writable: true, description: "AF 跳帧数", key_ranges: "skip_frame: u32" },
    ModuleMeta { name: "af_thres", group: "AF", writable: true, description: "AF 粗/精/终/重启阈值", key_ranges: "thres_*" },
    ModuleMeta { name: "af_step_size", group: "AF", writable: true, description: "AF 粗/精/终步长", key_ranges: "step_*" },
    ModuleMeta { name: "af_max_count", group: "AF", writable: true, description: "AF 最大搜索步数", key_ranges: "max_count: u32" },
    ModuleMeta { name: "af_win_weight", group: "AF", writable: true, description: "AF 8x8 对焦窗口权重", key_ranges: "wei[8][8]: u8" },
    ModuleMeta { name: "af_retrigger", group: "AF", writable: true, description: "触发一次 AF 重新对焦（只写，不入备份）", key_ranges: "retrigger: 1" },
    // IQ (24)
    ModuleMeta { name: "iq_ob", group: "IQ", writable: true, description: "黑电平 OB（Optical Black）", key_ranges: "enable: 0..=1, cofs: 0..=4095, avg_gain: 0..=64" },
    ModuleMeta { name: "iq_nr", group: "IQ", writable: true, description: "2D 降噪（Outlier/GBal/Filter/DBCS）", key_ranges: "mode: 0/1, filter_th_b/lut_b: 0..=1023" },
    ModuleMeta { name: "iq_cfa", group: "IQ", writable: true, description: "CFA 去马赛克与伪彩抑制 FCS", key_ranges: "fcs_weight: 0..=255, fcs_strength: 0..=15" },
    ModuleMeta { name: "iq_lca", group: "IQ", writable: true, description: "LCA 局部亮噪/彩噪滤波（压高 ISO 彩噪核心）", key_ranges: "enable: 0..=1, y_out_wt/c_out_wt: 0..=32" },
    ModuleMeta { name: "iq_gamma", group: "IQ", writable: true, description: "Gamma 曲线（129 点 LUT）", key_ranges: "enable: 0..=1, *_lut: 0..=1023 (len=129)" },
    ModuleMeta { name: "iq_tone", group: "IQ", writable: true, description: "Tone 色调曲线", key_ranges: "enable: 0..=1, lut_left(65)/lut_right(17): 0..=4095" },
    ModuleMeta { name: "iq_ccm", group: "IQ", writable: true, description: "CCM 颜色校正矩阵与 24 色相/饱和度表", key_ranges: "coef: -1024..=1023 (256=1X), hue_tab: 0..=255, sat/int_tab: -128..=127" },
    ModuleMeta { name: "iq_color", group: "IQ", writable: true, description: "色彩饱和度 c_con 与色彩抑制表", key_ranges: "enable: 0..=1, c_con: 0..=255 (128=1X), cconlut: 0..=1023" },
    ModuleMeta { name: "iq_contrast", group: "IQ", writable: true, description: "全局对比度 y_con 与局部对比度 LCE", key_ranges: "enable/lce_enable: 0..=1, y_con: 0..=255, lce_lum_wt_lut: 0..=191" },
    ModuleMeta { name: "iq_edge", group: "IQ", writable: true, description: "锐化与边缘增强", key_ranges: "enable: 0..=1, edge_enh_p/n: 0..=1023, str_flat: 0..=64, str_edge: 0..=255" },
    ModuleMeta { name: "iq_3dnr", group: "IQ", writable: true, description: "3D 时域降噪", key_ranges: "enable: 0..=1, snr_str/tnr_str: 0..=255, luma_3d_lut: 0..=127" },
    ModuleMeta { name: "iq_3dnr_misc", group: "IQ", writable: true, description: "3DNR ROI 杂项阈值", key_ranges: "md_roi/mc_roi/roi_mv_th/ds_th_roi" },
    ModuleMeta { name: "iq_pfr", group: "IQ", writable: true, description: "PFR 紫边抑制", key_ranges: "enable: 0..=1, pfr_strength: 0..=255, luma_th: 0..=1023" },
    ModuleMeta { name: "iq_wdr", group: "IQ", writable: true, description: "WDR 宽动态", key_ranges: "enable: 0..=1, strength/level: 0..=255, max/min_gain: 1..=255" },
    ModuleMeta { name: "iq_wdr_enh", group: "IQ", writable: true, description: "WDR ISO 增强比例", key_ranges: "enable: 0..=1, enh_ratio[17]: 128..=1023" },
    ModuleMeta { name: "iq_defog", group: "IQ", writable: true, description: "去雾（改善画面发灰）", key_ranges: "enable: 0..=1, outbld_wt: 0..=255" },
    ModuleMeta { name: "iq_shdr", group: "IQ", writable: true, description: "SHDR 多帧 HDR 融合参数", key_ranges: "nrs_enable/auto_ev_enable: 0..=1, fusion_diff_w: 0..=16" },
    ModuleMeta { name: "iq_post_sharpen_2", group: "IQ", writable: true, description: "后级锐化（3DNR 后拉回清晰度）", key_ranges: "enable: 0..=1, sharp_str/bright_halo_clip/dark_halo_clip: 0..=128" },
    ModuleMeta { name: "iq_cst", group: "IQ", writable: true, description: "CST 色彩空间转换与偏移", key_ranges: "y_ofs: -128..=127, cb/cr_ofs: 0..=255, cstp_ratio: 0..=8" },
    ModuleMeta { name: "iq_ycurve", group: "IQ", writable: true, description: "YCURVE 亮度曲线（129 点）", key_ranges: "enable: 0..=1, ycurve_lut[129]: 0..=255" },
    ModuleMeta { name: "iq_bnr", group: "IQ", writable: true, description: "AI ISP Bayer 降噪（BNR）参数", key_ranges: "enable/mo_adj_enable: 0..=1, reduce_ratio: 0..=128" },
    ModuleMeta { name: "iq_dne", group: "IQ", writable: true, description: "AI ISP DNE 增强参数", key_ranges: "enable/le_enable: 0..=1, effect: 0..=15, blend_gain_*: 0..=255" },
    ModuleMeta { name: "iq_smooth", group: "IQ", writable: true, description: "参数平滑过渡因子（ECS/VIG/Edge/WDR/Defog）", key_ranges: "0..=255 (0=禁用)" },
];

pub fn list_modules() -> &'static [ModuleMeta] {
    MODULES
}

struct RawItem {
    key: &'static str,
    group: char,
    item: usize,
    get_ioc: u32,
    set_ioc: u32,
    size: usize,
}

const BACKUP_ITEMS: &[RawItem] = &[
    // UI levels
    RawItem { key: "ui.nr_lv", group: 'q', item: IQT_ITEM_NR_LV, get_ioc: IQ_IOC_GET_NR_LV, set_ioc: IQ_IOC_SET_NR_LV, size: 8 },
    RawItem { key: "ui.sharpness_lv", group: 'q', item: IQT_ITEM_SHARPNESS_LV, get_ioc: IQ_IOC_GET_SHARPNESS_LV, set_ioc: IQ_IOC_SET_SHARPNESS_LV, size: 8 },
    RawItem { key: "ui.saturation_lv", group: 'q', item: IQT_ITEM_SATURATION_LV, get_ioc: IQ_IOC_GET_SATURATION_LV, set_ioc: IQ_IOC_SET_SATURATION_LV, size: 8 },
    RawItem { key: "ui.contrast_lv", group: 'q', item: IQT_ITEM_CONTRAST_LV, get_ioc: IQ_IOC_GET_CONTRAST_LV, set_ioc: IQ_IOC_SET_CONTRAST_LV, size: 8 },
    RawItem { key: "ui.brightness_lv", group: 'q', item: IQT_ITEM_BRIGHTNESS_LV, get_ioc: IQ_IOC_GET_BRIGHTNESS_LV, set_ioc: IQ_IOC_SET_BRIGHTNESS_LV, size: 8 },
    RawItem { key: "ui.night_mode", group: 'q', item: IQT_ITEM_NIGHT_MODE, get_ioc: IQ_IOC_GET_NIGHT_MODE, set_ioc: IQ_IOC_SET_NIGHT_MODE, size: 8 },
    RawItem { key: "ui.ycc_format", group: 'q', item: IQT_ITEM_YCC_FORMAT, get_ioc: IQ_IOC_GET_YCC_FORMAT, set_ioc: IQ_IOC_SET_YCC_FORMAT, size: 8 },
    RawItem { key: "ui.image_effect", group: 'q', item: IQT_ITEM_IMAGEEFFECT, get_ioc: IQ_IOC_GET_IMAGEEFFECT, set_ioc: IQ_IOC_SET_IMAGEEFFECT, size: 8 },
    RawItem { key: "ui.hue_shift", group: 'q', item: IQT_ITEM_HUE_SHIFT, get_ioc: IQ_IOC_GET_HUE_SHIFT, set_ioc: IQ_IOC_SET_HUE_SHIFT, size: 8 },
    RawItem { key: "ui.tone_lv", group: 'q', item: IQT_ITEM_TONE_LV, get_ioc: IQ_IOC_GET_TONE_LV, set_ioc: IQ_IOC_SET_TONE_LV, size: 8 },
    RawItem { key: "ui.3dnr_lv", group: 'q', item: IQT_ITEM_3DNR_LV, get_ioc: IQ_IOC_GET_3DNR_LV, set_ioc: IQ_IOC_SET_3DNR_LV, size: 8 },
    RawItem { key: "ui.gamma_lv", group: 'q', item: IQT_ITEM_GAMMA_LV, get_ioc: IQ_IOC_GET_GAMMA_LV, set_ioc: IQ_IOC_SET_GAMMA_LV, size: 8 },
    // AE
    RawItem { key: "ae_frequency", group: 'e', item: AET_ITEM_FREQUENCY, get_ioc: AE_IOC_GET_FREQUENCY, set_ioc: AE_IOC_SET_FREQUENCY, size: size_of::<AetFrequencyMode>() },
    RawItem { key: "ae_meter", group: 'e', item: AET_ITEM_METER, get_ioc: AE_IOC_GET_METER, set_ioc: AE_IOC_SET_METER, size: size_of::<AetMeterMode>() },
    RawItem { key: "ae_ev", group: 'e', item: AET_ITEM_EV, get_ioc: AE_IOC_GET_EV, set_ioc: AE_IOC_SET_EV, size: 8 },
    RawItem { key: "ae_expect_lum", group: 'e', item: AET_ITEM_EXPECT_LUM, get_ioc: AE_IOC_GET_EXPECT_LUM, set_ioc: AE_IOC_SET_EXPECT_LUM, size: size_of::<AetExpectLum>() },
    RawItem { key: "ae_la_clamp", group: 'e', item: AET_ITEM_LA_CLAMP, get_ioc: AE_IOC_GET_LA_CLAMP, set_ioc: AE_IOC_SET_LA_CLAMP, size: size_of::<AetLaClamp>() },
    RawItem { key: "ae_overexp", group: 'e', item: AET_ITEM_OVER_EXPOSURE, get_ioc: AE_IOC_GET_OVER_EXPOSURE, set_ioc: AE_IOC_SET_OVER_EXPOSURE, size: size_of::<AetOverExposure>() },
    RawItem { key: "ae_convergence", group: 'e', item: AET_ITEM_CONVERGENCE, get_ioc: AE_IOC_GET_CONVERGENCE, set_ioc: AE_IOC_SET_CONVERGENCE, size: size_of::<AetConvergence>() },
    RawItem { key: "ae_curve_gen_movie", group: 'e', item: AET_ITEM_CURVE_GEN_MOVIE, get_ioc: AE_IOC_GET_CURVE_GEN_MOVIE, set_ioc: AE_IOC_SET_CURVE_GEN_MOVIE, size: size_of::<AetCurveGenMovie>() },
    RawItem { key: "ae_curve_gen_photo", group: 'e', item: AET_ITEM_CURVE_GEN_PHOTO, get_ioc: AE_IOC_GET_CURVE_GEN_PHOTO, set_ioc: AE_IOC_SET_CURVE_GEN_PHOTO, size: size_of::<AetCurveGenPhoto>() },
    RawItem { key: "ae_meter_win", group: 'e', item: AET_ITEM_METER_WIN, get_ioc: AE_IOC_GET_METER_WIN, set_ioc: AE_IOC_SET_METER_WIN, size: size_of::<AetMeterWindow>() },
    RawItem { key: "ae_lum_gamma", group: 'e', item: AET_ITEM_LUM_GAMMA, get_ioc: AE_IOC_GET_LUM_GAMMA, set_ioc: AE_IOC_SET_LUM_GAMMA, size: size_of::<AetLumGamma>() },
    RawItem { key: "ae_shdr", group: 'e', item: AET_ITEM_SHDR, get_ioc: AE_IOC_GET_SHDR, set_ioc: AE_IOC_SET_SHDR, size: size_of::<AetShdr>() },
    RawItem { key: "ae_manual", group: 'e', item: AET_ITEM_MANUAL, get_ioc: AE_IOC_GET_MANUAL, set_ioc: AE_IOC_SET_MANUAL, size: size_of::<AetManual>() },
    RawItem { key: "ae_smart_ir", group: 'e', item: AET_ITEM_SMART_IR, get_ioc: AE_IOC_GET_SMART_IR, set_ioc: AE_IOC_SET_SMART_IR, size: size_of::<AetSmartIr>() },
    RawItem { key: "ae_expt_bound", group: 'e', item: AET_ITEM_EXPT_BOUND, get_ioc: AE_IOC_GET_EXPT_BOUND, set_ioc: AE_IOC_SET_EXPT_BOUND, size: size_of::<AetExptBound>() },
    RawItem { key: "ae_gain_bound", group: 'e', item: AET_ITEM_GAIN_BOUND, get_ioc: AE_IOC_GET_GAIN_BOUND, set_ioc: AE_IOC_SET_GAIN_BOUND, size: size_of::<AetGainBound>() },
    // AWB
    RawItem { key: "awb_scene", group: 'w', item: AWBT_ITEM_SCENE, get_ioc: AWB_IOC_GET_SCENE, set_ioc: AWB_IOC_SET_SCENE, size: 8 },
    RawItem { key: "awb_ratio", group: 'w', item: AWBT_ITEM_WB_RATIO, get_ioc: AWB_IOC_GET_USER_RATIO, set_ioc: AWB_IOC_SET_USER_RATIO, size: size_of::<AwbtWbRatio>() },
    RawItem { key: "awb_ca_th", group: 'w', item: AWBT_ITEM_CA_TH, get_ioc: AWB_IOC_GET_CA_TH, set_ioc: AWB_IOC_SET_CA_TH, size: size_of::<AwbtCaTh>() },
    RawItem { key: "awb_th", group: 'w', item: AWBT_ITEM_TH, get_ioc: AWB_IOC_GET_TH, set_ioc: AWB_IOC_SET_TH, size: size_of::<AwbtTh>() },
    RawItem { key: "awb_lv", group: 'w', item: AWBT_ITEM_LV, get_ioc: AWB_IOC_GET_LV, set_ioc: AWB_IOC_SET_LV, size: size_of::<AwbtLv>() },
    RawItem { key: "awb_ct_weight", group: 'w', item: AWBT_ITEM_CT_WEIGHT, get_ioc: AWB_IOC_GET_CT_WEIGHT, set_ioc: AWB_IOC_SET_CT_WEIGHT, size: size_of::<AwbtCtWeight>() },
    RawItem { key: "awb_target", group: 'w', item: AWBT_ITEM_TARGET, get_ioc: AWB_IOC_GET_TARGET, set_ioc: AWB_IOC_SET_TARGET, size: size_of::<AwbtTarget>() },
    RawItem { key: "awb_ct_info", group: 'w', item: AWBT_ITEM_CT_INFO, get_ioc: AWB_IOC_GET_CT_INFO, set_ioc: AWB_IOC_SET_CT_INFO, size: size_of::<AwbtCtInfo>() },
    RawItem { key: "awb_mwb_gain", group: 'w', item: AWBT_ITEM_MWB_GAIN, get_ioc: AWB_IOC_GET_MWB_GAIN, set_ioc: AWB_IOC_SET_MWB_GAIN, size: size_of::<AwbtMwbGain>() },
    RawItem { key: "awb_converge", group: 'w', item: AWBT_ITEM_CONVERGE, get_ioc: AWB_IOC_GET_CONVERGE, set_ioc: AWB_IOC_SET_CONVERGE, size: size_of::<AwbtConverge>() },
    RawItem { key: "awb_expand_block", group: 'w', item: AWBT_ITEM_EXPAND_BLOCK, get_ioc: AWB_IOC_GET_EXPAND_BLOCK, set_ioc: AWB_IOC_SET_EXPAND_BLOCK, size: size_of::<AwbtExpandBlock>() },
    RawItem { key: "awb_manual", group: 'w', item: AWBT_ITEM_MANUAL, get_ioc: AWB_IOC_GET_MANUAL, set_ioc: AWB_IOC_SET_MANUAL, size: size_of::<AwbtManual>() },
    RawItem { key: "awb_luma_weight", group: 'w', item: AWBT_ITEM_LUMA_WEIGHT, get_ioc: AWB_IOC_GET_LUMA_WEIGHT, set_ioc: AWB_IOC_SET_LUMA_WEIGHT, size: size_of::<AwbtLumaWeight>() },
    RawItem { key: "awb_gray_world", group: 'w', item: AWBT_ITEM_GRAY_WORLD_ENABLE, get_ioc: AWB_IOC_GET_GRAY_WORLD_ENABLE, set_ioc: AWB_IOC_SET_GRAY_WORLD_ENABLE, size: size_of::<AwbtGrayWorldEnable>() },
    // AF (optional driver; skipped automatically when nvt_af.ko is absent)
    RawItem { key: "af_enable", group: 'f', item: AFT_ITEM_ENABLE, get_ioc: AF_IOC_GET_ENABLE, set_ioc: AF_IOC_SET_ENABLE, size: size_of::<AftEnable>() },
    RawItem { key: "af_alg_method", group: 'f', item: AFT_ITEM_ALG_METHOD, get_ioc: AF_IOC_GET_ALG_METHOD, set_ioc: AF_IOC_SET_ALG_METHOD, size: size_of::<AftAlgMethod>() },
    RawItem { key: "af_shot_mode", group: 'f', item: AFT_ITEM_SHOT_MODE, get_ioc: AF_IOC_GET_SHOT_MODE, set_ioc: AF_IOC_SET_SHOT_MODE, size: size_of::<AftShotMode>() },
    RawItem { key: "af_search_dir", group: 'f', item: AFT_ITEM_SEARCH_DIR, get_ioc: AF_IOC_GET_SEARCH_DIR, set_ioc: AF_IOC_SET_SEARCH_DIR, size: size_of::<AftSearchDir>() },
    RawItem { key: "af_skip_frame", group: 'f', item: AFT_ITEM_SKIP_FRAME, get_ioc: AF_IOC_GET_SKIP_FRAME, set_ioc: AF_IOC_SET_SKIP_FRAME, size: size_of::<AftSkipFrame>() },
    RawItem { key: "af_thres", group: 'f', item: AFT_ITEM_THRES, get_ioc: AF_IOC_GET_THRES, set_ioc: AF_IOC_SET_THRES, size: size_of::<AftThres>() },
    RawItem { key: "af_step_size", group: 'f', item: AFT_ITEM_STEP_SIZE, get_ioc: AF_IOC_GET_STEP_SIZE, set_ioc: AF_IOC_SET_STEP_SIZE, size: size_of::<AftStepSize>() },
    RawItem { key: "af_max_count", group: 'f', item: AFT_ITEM_MAX_COUNT, get_ioc: AF_IOC_GET_MAX_COUNT, set_ioc: AF_IOC_SET_MAX_COUNT, size: size_of::<AftMaxCount>() },
    RawItem { key: "af_win_weight", group: 'f', item: AFT_ITEM_WIN_WEIGHT, get_ioc: AF_IOC_GET_WIN_WEIGHT, set_ioc: AF_IOC_SET_WIN_WEIGHT, size: size_of::<AftWinWeight>() },
    // IQ
    RawItem { key: "iq_ob", group: 'q', item: IQT_ITEM_OB_PARAM, get_ioc: IQ_IOC_GET_OB, set_ioc: IQ_IOC_SET_OB, size: size_of::<IqtObParam>() },
    RawItem { key: "iq_nr", group: 'q', item: IQT_ITEM_NR_PARAM, get_ioc: IQ_IOC_GET_NR, set_ioc: IQ_IOC_SET_NR, size: size_of::<IqtNrParam>() },
    RawItem { key: "iq_cfa", group: 'q', item: IQT_ITEM_CFA_PARAM, get_ioc: IQ_IOC_GET_CFA, set_ioc: IQ_IOC_SET_CFA, size: size_of::<IqtCfaParam>() },
    RawItem { key: "iq_lca", group: 'q', item: IQT_ITEM_LCA_PARAM, get_ioc: IQ_IOC_GET_LCA, set_ioc: IQ_IOC_SET_LCA, size: size_of::<IqtLcaParam>() },
    RawItem { key: "iq_gamma", group: 'q', item: IQT_ITEM_GAMMA_PARAM, get_ioc: IQ_IOC_GET_GAMMA, set_ioc: IQ_IOC_SET_GAMMA, size: size_of::<IqtGammaParamRaw>() },
    RawItem { key: "iq_ccm", group: 'q', item: IQT_ITEM_CCM_PARAM, get_ioc: IQ_IOC_GET_CCM, set_ioc: IQ_IOC_SET_CCM, size: size_of::<IqtCcmParam>() },
    RawItem { key: "iq_color", group: 'q', item: IQT_ITEM_COLOR_PARAM, get_ioc: IQ_IOC_GET_COLOR, set_ioc: IQ_IOC_SET_COLOR, size: size_of::<IqtColorParam>() },
    RawItem { key: "iq_contrast", group: 'q', item: IQT_ITEM_CONTRAST_PARAM, get_ioc: IQ_IOC_GET_CONTRAST, set_ioc: IQ_IOC_SET_CONTRAST, size: size_of::<IqtContrastParam>() },
    RawItem { key: "iq_edge", group: 'q', item: IQT_ITEM_EDGE_PARAM, get_ioc: IQ_IOC_GET_EDGE, set_ioc: IQ_IOC_SET_EDGE, size: size_of::<IqtEdgeParam>() },
    RawItem { key: "iq_3dnr", group: 'q', item: IQT_ITEM_3DNR_PARAM, get_ioc: IQ_IOC_GET_3DNR, set_ioc: IQ_IOC_SET_3DNR, size: size_of::<Iqt3dnrParam>() },
    RawItem { key: "iq_3dnr_misc", group: 'q', item: IQT_ITEM_3DNR_MISC_PARAM, get_ioc: IQ_IOC_GET_3DNR_MISC, set_ioc: IQ_IOC_SET_3DNR_MISC, size: size_of::<Iqt3dnrMiscParam>() },
    RawItem { key: "iq_pfr", group: 'q', item: IQT_ITEM_PFR_PARAM, get_ioc: IQ_IOC_GET_PFR, set_ioc: IQ_IOC_SET_PFR, size: size_of::<IqtPfrParam>() },
    RawItem { key: "iq_wdr", group: 'q', item: IQT_ITEM_WDR_PARAM, get_ioc: IQ_IOC_GET_WDR, set_ioc: IQ_IOC_SET_WDR, size: size_of::<IqtWdrParamRaw>() },
    RawItem { key: "iq_wdr_enh", group: 'q', item: IQT_ITEM_WDR_ENH_PARAM, get_ioc: IQ_IOC_GET_WDR_ENH, set_ioc: IQ_IOC_SET_WDR_ENH, size: size_of::<IqtWdrEnhParam>() },
    RawItem { key: "iq_defog", group: 'q', item: IQT_ITEM_DEFOG_PARAM, get_ioc: IQ_IOC_GET_DEFOG, set_ioc: IQ_IOC_SET_DEFOG, size: size_of::<IqtDefogParam>() },
    RawItem { key: "iq_shdr", group: 'q', item: IQT_ITEM_SHDR_PARAM, get_ioc: IQ_IOC_GET_SHDR, set_ioc: IQ_IOC_SET_SHDR, size: size_of::<IqtShdrParam>() },
    RawItem { key: "iq_post_sharpen_2", group: 'q', item: IQT_ITEM_POST_SHARPEN_2_PARAM, get_ioc: IQ_IOC_GET_POST_SHARPEN_2, set_ioc: IQ_IOC_SET_POST_SHARPEN_2, size: size_of::<IqtPostSharpen2Param>() },
    RawItem { key: "iq_cst", group: 'q', item: IQT_ITEM_CST_PARAM, get_ioc: IQ_IOC_GET_CST, set_ioc: IQ_IOC_SET_CST, size: size_of::<IqtCstParam>() },
    RawItem { key: "iq_ycurve", group: 'q', item: IQT_ITEM_YCURVE_PARAM, get_ioc: IQ_IOC_GET_YCURVE, set_ioc: IQ_IOC_SET_YCURVE, size: size_of::<IqtYcurveParam>() },
    RawItem { key: "iq_tone", group: 'q', item: IQT_ITEM_TONE_PARAM, get_ioc: IQ_IOC_GET_TONE, set_ioc: IQ_IOC_SET_TONE, size: size_of::<IqtToneParamRaw>() },
    RawItem { key: "iq_bnr", group: 'q', item: IQT_ITEM_BNR_PARAM, get_ioc: IQ_IOC_GET_BNR_PARAM, set_ioc: IQ_IOC_SET_BNR_PARAM, size: size_of::<IqtBnrParam>() },
    RawItem { key: "iq_dne", group: 'q', item: IQT_ITEM_DNE_PARAM, get_ioc: IQ_IOC_GET_DNE_PARAM, set_ioc: IQ_IOC_SET_DNE_PARAM, size: size_of::<IqtDneParamRaw>() },
    RawItem { key: "iq_smooth", group: 'q', item: IQT_ITEM_SMOOTH_PARAM, get_ioc: IQ_IOC_GET_SMOOTH_PARAM, set_ioc: IQ_IOC_SET_SMOOTH_PARAM, size: size_of::<IqtSmoothParam>() },
];

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupFile {
    pub isp_id: u32,
    pub demon_version: u32,
    pub items: BTreeMap<String, String>,
    pub skipped: Vec<String>,
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

fn from_hex(s: &str) -> Result<Vec<u8>> {
    if s.len() % 2 != 0 {
        bail!("hex 字符串长度必须是偶数");
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let b = s.as_bytes();
    let val = |c: u8| -> Result<u8> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => bail!("非法 hex 字符: {}", c as char),
        }
    };
    for i in (0..b.len()).step_by(2) {
        out.push((val(b[i])? << 4) | val(b[i + 1])?);
    }
    Ok(out)
}

pub fn backup_all(client: &mut IspClient, isp_id: u32) -> Result<BackupFile> {
    let mut items = BTreeMap::new();
    let mut skipped = Vec::new();
    for entry in BACKUP_ITEMS {
        if client.size_tables.check(entry.group, entry.item, entry.size).is_err() {
            skipped.push(format!("{}:unavailable_or_size_mismatch", entry.key));
            continue;
        }
        let mut req = vec![0u8; entry.size];
        req[0..4].copy_from_slice(&isp_id.to_le_bytes());
        match client.ioctl_get(entry.get_ioc, &req) {
            Ok(data) => {
                items.insert(entry.key.to_string(), to_hex(&data));
            }
            Err(e) => {
                skipped.push(format!("{}:{}", entry.key, e));
            }
        }
    }
    Ok(BackupFile {
        isp_id,
        demon_version: client.demon_version,
        items,
        skipped,
    })
}

pub fn rollback_from_backup(
    client: &mut IspClient,
    backup: &BackupFile,
    filter_modules: Option<&[String]>,
) -> Result<(Vec<String>, Vec<String>)> {
    let mut restored = Vec::new();
    let mut skipped = Vec::new();
    for entry in BACKUP_ITEMS {
        if let Some(filter) = filter_modules {
            let matched = filter.iter().any(|m| {
                m == entry.key || (m == "ui" && entry.key.starts_with("ui."))
            });
            if !matched {
                continue;
            }
        }
        let Some(hex) = backup.items.get(entry.key) else {
            continue;
        };
        let bytes = from_hex(hex)?;
        if bytes.len() != entry.size {
            skipped.push(format!("{}:backup_size_mismatch", entry.key));
            continue;
        }
        client.size_tables.check(entry.group, entry.item, entry.size)?;
        client.ioctl_set(entry.set_ioc, &bytes)?;
        restored.push(entry.key.to_string());
    }
    Ok((restored, skipped))
}

fn gamma_to_json(g: &IqtGammaParamRaw) -> Value {
    json!({
        "id": g.id, "enable": g.enable, "mode": g.mode, "auto_sel": g.auto_sel,
        "manual_separate_enable": g.manual_separate_enable,
        "manual_lut": g.manual_lut.to_vec(), "manual_lut_r": g.manual_lut_r.to_vec(), "manual_lut_b": g.manual_lut_b.to_vec(),
        "auto_set0_level": g.auto_set0_level, "auto_set0_lut": g.auto_set0_lut.to_vec(),
        "auto_set1_level": g.auto_set1_level, "auto_set1_lut": g.auto_set1_lut.to_vec(),
        "auto_set2_level": g.auto_set2_level, "auto_set2_lut": g.auto_set2_lut.to_vec(),
        "auto_set3_level": g.auto_set3_level, "auto_set3_lut": g.auto_set3_lut.to_vec(),
        "auto_set4_level": g.auto_set4_level, "auto_set4_lut": g.auto_set4_lut.to_vec(),
        "auto_param": g.auto_param,
    })
}

fn copy_arr_u32<const N: usize>(dst: &mut [u32; N], v: &Value, name: &str, max_v: u32) -> Result<()> {
    let arr = v.as_array().with_context(|| format!("{} 必须是数组", name))?;
    if arr.len() != N {
        bail!("{} 长度必须为 {}，实际 {}", name, N, arr.len());
    }
    for (i, item) in arr.iter().enumerate() {
        let x = item.as_u64().with_context(|| format!("{}[{}] 必须是无符号整数", name, i))? as u32;
        if x > max_v {
            bail!("{}[{}]={} 超出范围 0..={}", name, i, x, max_v);
        }
        dst[i] = x;
    }
    Ok(())
}

fn copy_arr_u16<const N: usize>(dst: &mut [u16; N], v: &Value, name: &str, max_v: u16) -> Result<()> {
    let arr = v.as_array().with_context(|| format!("{} 必须是数组", name))?;
    if arr.len() != N {
        bail!("{} 长度必须为 {}，实际 {}", name, N, arr.len());
    }
    for (i, item) in arr.iter().enumerate() {
        let x = item.as_u64().with_context(|| format!("{}[{}] 必须是无符号整数", name, i))?;
        if x > max_v as u64 {
            bail!("{}[{}]={} 超出范围 0..={}", name, i, x, max_v);
        }
        dst[i] = x as u16;
    }
    Ok(())
}

fn gamma_from_json(v: &Value) -> Result<IqtGammaParamRaw> {
    let mut g = IqtGammaParamRaw {
        id: v["id"].as_u64().context("缺少 id")? as u32,
        enable: v["enable"].as_i64().context("缺少 enable")? as i32,
        mode: v["mode"].as_u64().context("缺少 mode")? as u32,
        auto_sel: v["auto_sel"].as_u64().context("缺少 auto_sel")? as u32,
        manual_separate_enable: v["manual_separate_enable"].as_i64().context("缺少 manual_separate_enable")? as i32,
        manual_lut: [0; IQ_GAMMA_LEN], manual_lut_r: [0; IQ_GAMMA_LEN], manual_lut_b: [0; IQ_GAMMA_LEN],
        auto_set0_level: v["auto_set0_level"].as_u64().context("缺少 auto_set0_level")? as u32, auto_set0_lut: [0; IQ_GAMMA_LEN],
        auto_set1_level: v["auto_set1_level"].as_u64().context("缺少 auto_set1_level")? as u32, auto_set1_lut: [0; IQ_GAMMA_LEN],
        auto_set2_level: v["auto_set2_level"].as_u64().context("缺少 auto_set2_level")? as u32, auto_set2_lut: [0; IQ_GAMMA_LEN],
        auto_set3_level: v["auto_set3_level"].as_u64().context("缺少 auto_set3_level")? as u32, auto_set3_lut: [0; IQ_GAMMA_LEN],
        auto_set4_level: v["auto_set4_level"].as_u64().context("缺少 auto_set4_level")? as u32, auto_set4_lut: [0; IQ_GAMMA_LEN],
        auto_param: serde_json::from_value(v["auto_param"].clone())?,
    };
    copy_arr_u32(&mut g.manual_lut, &v["manual_lut"], "manual_lut", 1023)?;
    copy_arr_u32(&mut g.manual_lut_r, &v["manual_lut_r"], "manual_lut_r", 1023)?;
    copy_arr_u32(&mut g.manual_lut_b, &v["manual_lut_b"], "manual_lut_b", 1023)?;
    copy_arr_u32(&mut g.auto_set0_lut, &v["auto_set0_lut"], "auto_set0_lut", 1023)?;
    copy_arr_u32(&mut g.auto_set1_lut, &v["auto_set1_lut"], "auto_set1_lut", 1023)?;
    copy_arr_u32(&mut g.auto_set2_lut, &v["auto_set2_lut"], "auto_set2_lut", 1023)?;
    copy_arr_u32(&mut g.auto_set3_lut, &v["auto_set3_lut"], "auto_set3_lut", 1023)?;
    copy_arr_u32(&mut g.auto_set4_lut, &v["auto_set4_lut"], "auto_set4_lut", 1023)?;
    Ok(g)
}

fn tone_to_json(t: &IqtToneParamRaw) -> Value {
    json!({
        "id": t.id, "enable": t.enable, "mode": t.mode, "auto_sel": t.auto_sel,
        "tone_in_yv_blend_lut": t.tone_in_yv_blend_lut,
        "manual_lut_left": t.manual_lut_left.to_vec(), "manual_lut_right": t.manual_lut_right.to_vec(),
        "auto_set0_level": t.auto_set0_level, "auto_set0_lut_left": t.auto_set0_lut_left.to_vec(), "auto_set0_lut_right": t.auto_set0_lut_right.to_vec(),
        "auto_set1_level": t.auto_set1_level, "auto_set1_lut_left": t.auto_set1_lut_left.to_vec(), "auto_set1_lut_right": t.auto_set1_lut_right.to_vec(),
        "auto_set2_level": t.auto_set2_level, "auto_set2_lut_left": t.auto_set2_lut_left.to_vec(), "auto_set2_lut_right": t.auto_set2_lut_right.to_vec(),
        "auto_set3_level": t.auto_set3_level, "auto_set3_lut_left": t.auto_set3_lut_left.to_vec(), "auto_set3_lut_right": t.auto_set3_lut_right.to_vec(),
        "auto_set4_level": t.auto_set4_level, "auto_set4_lut_left": t.auto_set4_lut_left.to_vec(), "auto_set4_lut_right": t.auto_set4_lut_right.to_vec(),
        "auto_param": t.auto_param,
    })
}

fn tone_from_json(v: &Value) -> Result<IqtToneParamRaw> {
    let mut t = IqtToneParamRaw {
        id: v["id"].as_u64().context("缺少 id")? as u32,
        enable: v["enable"].as_i64().context("缺少 enable")? as i32,
        mode: v["mode"].as_u64().context("缺少 mode")? as u32,
        auto_sel: v["auto_sel"].as_u64().context("缺少 auto_sel")? as u32,
        tone_in_yv_blend_lut: serde_json::from_value(v["tone_in_yv_blend_lut"].clone())?,
        manual_lut_left: [0; IQ_TONE_LEFT_NUM], manual_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_set0_level: v["auto_set0_level"].as_u64().context("缺少 auto_set0_level")? as u32, auto_set0_lut_left: [0; IQ_TONE_LEFT_NUM], auto_set0_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_set1_level: v["auto_set1_level"].as_u64().context("缺少 auto_set1_level")? as u32, auto_set1_lut_left: [0; IQ_TONE_LEFT_NUM], auto_set1_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_set2_level: v["auto_set2_level"].as_u64().context("缺少 auto_set2_level")? as u32, auto_set2_lut_left: [0; IQ_TONE_LEFT_NUM], auto_set2_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_set3_level: v["auto_set3_level"].as_u64().context("缺少 auto_set3_level")? as u32, auto_set3_lut_left: [0; IQ_TONE_LEFT_NUM], auto_set3_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_set4_level: v["auto_set4_level"].as_u64().context("缺少 auto_set4_level")? as u32, auto_set4_lut_left: [0; IQ_TONE_LEFT_NUM], auto_set4_lut_right: [0; IQ_TONE_RIGHT_NUM],
        auto_param: serde_json::from_value(v["auto_param"].clone())?,
    };
    copy_arr_u16(&mut t.manual_lut_left, &v["manual_lut_left"], "manual_lut_left", 4095)?;
    copy_arr_u16(&mut t.manual_lut_right, &v["manual_lut_right"], "manual_lut_right", 4095)?;
    copy_arr_u16(&mut t.auto_set0_lut_left, &v["auto_set0_lut_left"], "auto_set0_lut_left", 4095)?;
    copy_arr_u16(&mut t.auto_set0_lut_right, &v["auto_set0_lut_right"], "auto_set0_lut_right", 4095)?;
    copy_arr_u16(&mut t.auto_set1_lut_left, &v["auto_set1_lut_left"], "auto_set1_lut_left", 4095)?;
    copy_arr_u16(&mut t.auto_set1_lut_right, &v["auto_set1_lut_right"], "auto_set1_lut_right", 4095)?;
    copy_arr_u16(&mut t.auto_set2_lut_left, &v["auto_set2_lut_left"], "auto_set2_lut_left", 4095)?;
    copy_arr_u16(&mut t.auto_set2_lut_right, &v["auto_set2_lut_right"], "auto_set2_lut_right", 4095)?;
    copy_arr_u16(&mut t.auto_set3_lut_left, &v["auto_set3_lut_left"], "auto_set3_lut_left", 4095)?;
    copy_arr_u16(&mut t.auto_set3_lut_right, &v["auto_set3_lut_right"], "auto_set3_lut_right", 4095)?;
    copy_arr_u16(&mut t.auto_set4_lut_left, &v["auto_set4_lut_left"], "auto_set4_lut_left", 4095)?;
    copy_arr_u16(&mut t.auto_set4_lut_right, &v["auto_set4_lut_right"], "auto_set4_lut_right", 4095)?;
    Ok(t)
}

fn wdr_to_json(w: &IqtWdrParamRaw) -> Value {
    json!({
        "id": w.id, "enable": w.enable, "mode": w.mode,
        "subimg_size_h": w.subimg_size_h, "subimg_size_v": w.subimg_size_v,
        "max_gain": w.max_gain, "min_gain": w.min_gain,
        "halo_ratio": w.halo_ratio, "halo_slope": w.halo_slope, "fbc_ratio": w.fbc_ratio,
        "gain_protect_str": w.gain_protect_str,
        "lut_left": w.lut_left.to_vec(), "lut_right": w.lut_right.to_vec(),
        "manual_param": w.manual_param, "auto_param": w.auto_param,
    })
}

fn wdr_from_json(v: &Value) -> Result<IqtWdrParamRaw> {
    let mut w = IqtWdrParamRaw {
        id: v["id"].as_u64().context("缺少 id")? as u32,
        enable: v["enable"].as_i64().context("缺少 enable")? as i32,
        mode: v["mode"].as_u64().context("缺少 mode")? as u32,
        subimg_size_h: v["subimg_size_h"].as_u64().context("缺少 subimg_size_h")? as u32,
        subimg_size_v: v["subimg_size_v"].as_u64().context("缺少 subimg_size_v")? as u32,
        max_gain: v["max_gain"].as_u64().context("缺少 max_gain")? as u32,
        min_gain: v["min_gain"].as_u64().context("缺少 min_gain")? as u32,
        halo_ratio: v["halo_ratio"].as_u64().context("缺少 halo_ratio")? as u8,
        halo_slope: v["halo_slope"].as_u64().context("缺少 halo_slope")? as u8,
        fbc_ratio: v["fbc_ratio"].as_u64().context("缺少 fbc_ratio")? as u8,
        gain_protect_str: v["gain_protect_str"].as_u64().context("缺少 gain_protect_str")? as u16,
        lut_left: [0; IQ_WDR_LEFT_NUM], lut_right: [0; IQ_WDR_RIGHT_NUM],
        manual_param: serde_json::from_value(v["manual_param"].clone())?,
        auto_param: serde_json::from_value(v["auto_param"].clone())?,
    };
    copy_arr_u16(&mut w.lut_left, &v["lut_left"], "lut_left", 4095)?;
    copy_arr_u16(&mut w.lut_right, &v["lut_right"], "lut_right", 4095)?;
    Ok(w)
}

fn dne_to_json(d: &IqtDneParamRaw) -> Value {
    json!({
        "id": d.id, "enable": d.enable, "le_enable": d.le_enable, "mode": d.mode, "le_sel": d.le_sel,
        "le_lut_l": d.le_lut_l.to_vec(), "le_lut_r": d.le_lut_r.to_vec(),
        "reduce_ratio": d.reduce_ratio, "manual_param": d.manual_param, "auto_param": d.auto_param,
    })
}

fn dne_from_json(v: &Value) -> Result<IqtDneParamRaw> {
    let mut d = IqtDneParamRaw {
        id: v["id"].as_u64().context("缺少 id")? as u32,
        enable: v["enable"].as_i64().context("缺少 enable")? as i32,
        le_enable: v["le_enable"].as_i64().context("缺少 le_enable")? as i32,
        mode: v["mode"].as_u64().context("缺少 mode")? as u32,
        le_sel: v["le_sel"].as_u64().context("缺少 le_sel")? as u32,
        le_lut_l: [0; IQ_DNE_LE_LUT_L], le_lut_r: [0; IQ_DNE_LE_LUT_R],
        reduce_ratio: v["reduce_ratio"].as_u64().context("缺少 reduce_ratio")? as u32,
        manual_param: serde_json::from_value(v["manual_param"].clone())?,
        auto_param: serde_json::from_value(v["auto_param"].clone())?,
    };
    copy_arr_u16(&mut d.le_lut_l, &v["le_lut_l"], "le_lut_l", 4095)?;
    copy_arr_u16(&mut d.le_lut_r, &v["le_lut_r"], "le_lut_r", 4095)?;
    Ok(d)
}

pub fn get_ui_level(client: &mut IspClient, isp_id: u32, item: usize, ioc: u32) -> Result<i32> {
    client.size_tables.check('q', item, size_of::<IsptUiLevel>())?;
    let req = IsptUiLevel { id: isp_id, value: 0 };
    let resp = client.ioctl_get(ioc, &req.to_bytes())?;
    Ok(IsptUiLevel::from_bytes(&resp)?.value)
}

pub fn set_ui_level(client: &mut IspClient, isp_id: u32, item: usize, ioc: u32, value: i32) -> Result<()> {
    client.size_tables.check('q', item, size_of::<IsptUiLevel>())?;
    let req = IsptUiLevel { id: isp_id, value };
    client.ioctl_set(ioc, &req.to_bytes())
}

pub fn get_struct<T: WireStruct>(client: &mut IspClient, group: char, item: usize, ioc: u32, isp_id: u32) -> Result<T> {
    client.size_tables.check(group, item, size_of::<T>())?;
    let mut req = vec![0u8; size_of::<T>()];
    req[0..4].copy_from_slice(&isp_id.to_le_bytes());
    let resp = client.ioctl_get(ioc, &req)?;
    T::from_bytes(&resp)
}

pub fn set_struct<T: WireStruct>(client: &mut IspClient, group: char, item: usize, ioc: u32, val: &T) -> Result<()> {
    client.size_tables.check(group, item, size_of::<T>())?;
    client.ioctl_set(ioc, &val.to_bytes())
}

fn agg_16(bins: &[u16; 128]) -> [u32; 16] {
    let mut out = [0u32; 16];
    for (i, &v) in bins.iter().enumerate() {
        out[i / 8] += v as u32;
    }
    out
}

pub fn get_module(client: &mut IspClient, isp_id: u32, module: &str) -> Result<Value> {
    match module {
        "histo" => {
            let h: IsptHistoData = get_struct(client, 'c', ISPT_ITEM_HISTO_DATA, ISP_IOC_GET_HISTO_DATA, isp_id)?;
            Ok(json!({
                "valid": h.valid,
                "pre_wdr_16": agg_16(&h.histo_rslt.hist_stcs_pre_wdr),
                "post_wdr_16": agg_16(&h.histo_rslt.hist_stcs_post_wdr),
                "pre_wdr_128": h.histo_rslt.hist_stcs_pre_wdr.to_vec(),
                "post_wdr_128": h.histo_rslt.hist_stcs_post_wdr.to_vec(),
            }))
        }
        "ui" => Ok(json!({
            "brightness_lv": get_ui_level(client, isp_id, IQT_ITEM_BRIGHTNESS_LV, IQ_IOC_GET_BRIGHTNESS_LV)?,
            "contrast_lv": get_ui_level(client, isp_id, IQT_ITEM_CONTRAST_LV, IQ_IOC_GET_CONTRAST_LV)?,
            "saturation_lv": get_ui_level(client, isp_id, IQT_ITEM_SATURATION_LV, IQ_IOC_GET_SATURATION_LV)?,
            "sharpness_lv": get_ui_level(client, isp_id, IQT_ITEM_SHARPNESS_LV, IQ_IOC_GET_SHARPNESS_LV)?,
            "nr_lv": get_ui_level(client, isp_id, IQT_ITEM_NR_LV, IQ_IOC_GET_NR_LV)?,
            "3dnr_lv": get_ui_level(client, isp_id, IQT_ITEM_3DNR_LV, IQ_IOC_GET_3DNR_LV)?,
            "tone_lv": get_ui_level(client, isp_id, IQT_ITEM_TONE_LV, IQ_IOC_GET_TONE_LV)?,
            "gamma_lv": get_ui_level(client, isp_id, IQT_ITEM_GAMMA_LV, IQ_IOC_GET_GAMMA_LV)?,
            "hue_shift": get_ui_level(client, isp_id, IQT_ITEM_HUE_SHIFT, IQ_IOC_GET_HUE_SHIFT)?,
            "night_mode": get_ui_level(client, isp_id, IQT_ITEM_NIGHT_MODE, IQ_IOC_GET_NIGHT_MODE)?,
            "ycc_format": get_ui_level(client, isp_id, IQT_ITEM_YCC_FORMAT, IQ_IOC_GET_YCC_FORMAT)?,
            "image_effect": get_ui_level(client, isp_id, IQT_ITEM_IMAGEEFFECT, IQ_IOC_GET_IMAGEEFFECT)?,
        })),
        // AE
        "ae_status" => {
            let s: AetStatusInfo = get_struct(client, 'e', AET_ITEM_STATUS, AE_IOC_GET_STATUS, isp_id)?;
            let st = &s.status_info;
            Ok(json!({
                "lv": st.lv, "lv_base": st.lv_base,
                "lv_float": if st.lv_base > 0 { (st.lv as f64 / st.lv_base as f64 * 100.0).round() / 100.0 } else { 0.0 },
                "lum": st.lum, "hist_lum": st.hist_lum, "expect_lum": st.expect_lum,
                "overexp_adj": st.overexp_adj, "overexp_cnt_permille": st.overexp_cnt,
                "expotime_us": st.expotime, "iso_gain": st.iso_gain,
                "sensor_gain": st.sensor_gain, "dgain": st.dgain,
                "fps_x100": st.fps, "mf_num": st.mf_num,
            }))
        }
        "ae_frequency" => Ok(serde_json::to_value(get_struct::<AetFrequencyMode>(client, 'e', AET_ITEM_FREQUENCY, AE_IOC_GET_FREQUENCY, isp_id)?)?),
        "ae_meter" => Ok(serde_json::to_value(get_struct::<AetMeterMode>(client, 'e', AET_ITEM_METER, AE_IOC_GET_METER, isp_id)?)?),
        "ae_ev" => {
            client.size_tables.check('e', AET_ITEM_EV, 8)?;
            let req = IsptUiLevel { id: isp_id, value: 0 };
            let v = IsptUiLevel::from_bytes(&client.ioctl_get(AE_IOC_GET_EV, &req.to_bytes())?)?.value;
            Ok(json!({ "ev": v }))
        }
        "ae_expect_lum" => Ok(serde_json::to_value(get_struct::<AetExpectLum>(client, 'e', AET_ITEM_EXPECT_LUM, AE_IOC_GET_EXPECT_LUM, isp_id)?)?),
        "ae_la_clamp" => Ok(serde_json::to_value(get_struct::<AetLaClamp>(client, 'e', AET_ITEM_LA_CLAMP, AE_IOC_GET_LA_CLAMP, isp_id)?)?),
        "ae_overexp" => Ok(serde_json::to_value(get_struct::<AetOverExposure>(client, 'e', AET_ITEM_OVER_EXPOSURE, AE_IOC_GET_OVER_EXPOSURE, isp_id)?)?),
        "ae_convergence" => Ok(serde_json::to_value(get_struct::<AetConvergence>(client, 'e', AET_ITEM_CONVERGENCE, AE_IOC_GET_CONVERGENCE, isp_id)?)?),
        "ae_curve_gen_movie" => Ok(serde_json::to_value(get_struct::<AetCurveGenMovie>(client, 'e', AET_ITEM_CURVE_GEN_MOVIE, AE_IOC_GET_CURVE_GEN_MOVIE, isp_id)?)?),
        "ae_curve_gen_photo" => Ok(serde_json::to_value(get_struct::<AetCurveGenPhoto>(client, 'e', AET_ITEM_CURVE_GEN_PHOTO, AE_IOC_GET_CURVE_GEN_PHOTO, isp_id)?)?),
        "ae_meter_win" => Ok(serde_json::to_value(get_struct::<AetMeterWindow>(client, 'e', AET_ITEM_METER_WIN, AE_IOC_GET_METER_WIN, isp_id)?)?),
        "ae_lum_gamma" => Ok(serde_json::to_value(get_struct::<AetLumGamma>(client, 'e', AET_ITEM_LUM_GAMMA, AE_IOC_GET_LUM_GAMMA, isp_id)?)?),
        "ae_shdr" => Ok(serde_json::to_value(get_struct::<AetShdr>(client, 'e', AET_ITEM_SHDR, AE_IOC_GET_SHDR, isp_id)?)?),
        "ae_smart_ir" => Ok(serde_json::to_value(get_struct::<AetSmartIr>(client, 'e', AET_ITEM_SMART_IR, AE_IOC_GET_SMART_IR, isp_id)?)?),
        "ae_expt_bound" => Ok(serde_json::to_value(get_struct::<AetExptBound>(client, 'e', AET_ITEM_EXPT_BOUND, AE_IOC_GET_EXPT_BOUND, isp_id)?)?),
        "ae_gain_bound" => Ok(serde_json::to_value(get_struct::<AetGainBound>(client, 'e', AET_ITEM_GAIN_BOUND, AE_IOC_GET_GAIN_BOUND, isp_id)?)?),
        "ae_manual" => Ok(serde_json::to_value(get_struct::<AetManual>(client, 'e', AET_ITEM_MANUAL, AE_IOC_GET_MANUAL, isp_id)?.manual)?),
        // AWB
        "awb_status" => Ok(serde_json::to_value(get_struct::<AwbtStatus>(client, 'w', AWBT_ITEM_STATUS, AWB_IOC_GET_STATUS, isp_id)?.status)?),
        "awb_scene" => {
            client.size_tables.check('w', AWBT_ITEM_SCENE, 8)?;
            let req = IsptUiLevel { id: isp_id, value: 0 };
            let v = IsptUiLevel::from_bytes(&client.ioctl_get(AWB_IOC_GET_SCENE, &req.to_bytes())?)?.value;
            Ok(json!({ "scene": v }))
        }
        "awb_ratio" => {
            let r: AwbtWbRatio = get_struct(client, 'w', AWBT_ITEM_WB_RATIO, AWB_IOC_GET_USER_RATIO, isp_id)?;
            Ok(json!({ "r": r.r, "b": r.b }))
        }
        "awb_ca_th" => Ok(serde_json::to_value(get_struct::<AwbtCaTh>(client, 'w', AWBT_ITEM_CA_TH, AWB_IOC_GET_CA_TH, isp_id)?)?),
        "awb_th" => Ok(serde_json::to_value(get_struct::<AwbtTh>(client, 'w', AWBT_ITEM_TH, AWB_IOC_GET_TH, isp_id)?)?),
        "awb_lv" => Ok(serde_json::to_value(get_struct::<AwbtLv>(client, 'w', AWBT_ITEM_LV, AWB_IOC_GET_LV, isp_id)?)?),
        "awb_ct_weight" => Ok(serde_json::to_value(get_struct::<AwbtCtWeight>(client, 'w', AWBT_ITEM_CT_WEIGHT, AWB_IOC_GET_CT_WEIGHT, isp_id)?)?),
        "awb_target" => Ok(serde_json::to_value(get_struct::<AwbtTarget>(client, 'w', AWBT_ITEM_TARGET, AWB_IOC_GET_TARGET, isp_id)?)?),
        "awb_ct_info" => Ok(serde_json::to_value(get_struct::<AwbtCtInfo>(client, 'w', AWBT_ITEM_CT_INFO, AWB_IOC_GET_CT_INFO, isp_id)?)?),
        "awb_mwb_gain" => Ok(serde_json::to_value(get_struct::<AwbtMwbGain>(client, 'w', AWBT_ITEM_MWB_GAIN, AWB_IOC_GET_MWB_GAIN, isp_id)?)?),
        "awb_converge" => Ok(serde_json::to_value(get_struct::<AwbtConverge>(client, 'w', AWBT_ITEM_CONVERGE, AWB_IOC_GET_CONVERGE, isp_id)?)?),
        "awb_expand_block" => Ok(serde_json::to_value(get_struct::<AwbtExpandBlock>(client, 'w', AWBT_ITEM_EXPAND_BLOCK, AWB_IOC_GET_EXPAND_BLOCK, isp_id)?)?),
        "awb_luma_weight" => Ok(serde_json::to_value(get_struct::<AwbtLumaWeight>(client, 'w', AWBT_ITEM_LUMA_WEIGHT, AWB_IOC_GET_LUMA_WEIGHT, isp_id)?)?),
        "awb_gray_world" => Ok(serde_json::to_value(get_struct::<AwbtGrayWorldEnable>(client, 'w', AWBT_ITEM_GRAY_WORLD_ENABLE, AWB_IOC_GET_GRAY_WORLD_ENABLE, isp_id)?)?),
        "awb_manual" => Ok(serde_json::to_value(get_struct::<AwbtManual>(client, 'w', AWBT_ITEM_MANUAL, AWB_IOC_GET_MANUAL, isp_id)?.manual)?),
        // AF
        "af_exec_status" => Ok(serde_json::to_value(get_struct::<AftExecSts>(client, 'f', AFT_ITEM_EXEC_STATUS, AF_IOC_GET_EXEC_STS, isp_id)?)?),
        "af_va_sta" => Ok(serde_json::to_value(get_struct::<AftVaSta>(client, 'f', AFT_ITEM_VA_STA, AF_IOC_GET_VA_STA, isp_id)?)?),
        "af_enable" => Ok(serde_json::to_value(get_struct::<AftEnable>(client, 'f', AFT_ITEM_ENABLE, AF_IOC_GET_ENABLE, isp_id)?)?),
        "af_alg_method" => Ok(serde_json::to_value(get_struct::<AftAlgMethod>(client, 'f', AFT_ITEM_ALG_METHOD, AF_IOC_GET_ALG_METHOD, isp_id)?)?),
        "af_shot_mode" => Ok(serde_json::to_value(get_struct::<AftShotMode>(client, 'f', AFT_ITEM_SHOT_MODE, AF_IOC_GET_SHOT_MODE, isp_id)?)?),
        "af_search_dir" => Ok(serde_json::to_value(get_struct::<AftSearchDir>(client, 'f', AFT_ITEM_SEARCH_DIR, AF_IOC_GET_SEARCH_DIR, isp_id)?)?),
        "af_skip_frame" => Ok(serde_json::to_value(get_struct::<AftSkipFrame>(client, 'f', AFT_ITEM_SKIP_FRAME, AF_IOC_GET_SKIP_FRAME, isp_id)?)?),
        "af_thres" => Ok(serde_json::to_value(get_struct::<AftThres>(client, 'f', AFT_ITEM_THRES, AF_IOC_GET_THRES, isp_id)?)?),
        "af_step_size" => Ok(serde_json::to_value(get_struct::<AftStepSize>(client, 'f', AFT_ITEM_STEP_SIZE, AF_IOC_GET_STEP_SIZE, isp_id)?)?),
        "af_max_count" => Ok(serde_json::to_value(get_struct::<AftMaxCount>(client, 'f', AFT_ITEM_MAX_COUNT, AF_IOC_GET_MAX_COUNT, isp_id)?)?),
        "af_win_weight" => Ok(serde_json::to_value(get_struct::<AftWinWeight>(client, 'f', AFT_ITEM_WIN_WEIGHT, AF_IOC_GET_WIN_WEIGHT, isp_id)?)?),
        // IQ
        "iq_ob" => Ok(serde_json::to_value(get_struct::<IqtObParam>(client, 'q', IQT_ITEM_OB_PARAM, IQ_IOC_GET_OB, isp_id)?)?),
        "iq_nr" => Ok(serde_json::to_value(get_struct::<IqtNrParam>(client, 'q', IQT_ITEM_NR_PARAM, IQ_IOC_GET_NR, isp_id)?)?),
        "iq_cfa" => Ok(serde_json::to_value(get_struct::<IqtCfaParam>(client, 'q', IQT_ITEM_CFA_PARAM, IQ_IOC_GET_CFA, isp_id)?)?),
        "iq_lca" => Ok(serde_json::to_value(get_struct::<IqtLcaParam>(client, 'q', IQT_ITEM_LCA_PARAM, IQ_IOC_GET_LCA, isp_id)?)?),
        "iq_gamma" => Ok(gamma_to_json(&get_struct::<IqtGammaParamRaw>(client, 'q', IQT_ITEM_GAMMA_PARAM, IQ_IOC_GET_GAMMA, isp_id)?)),
        "iq_ccm" => Ok(serde_json::to_value(get_struct::<IqtCcmParam>(client, 'q', IQT_ITEM_CCM_PARAM, IQ_IOC_GET_CCM, isp_id)?)?),
        "iq_color" => Ok(serde_json::to_value(get_struct::<IqtColorParam>(client, 'q', IQT_ITEM_COLOR_PARAM, IQ_IOC_GET_COLOR, isp_id)?)?),
        "iq_contrast" => Ok(serde_json::to_value(get_struct::<IqtContrastParam>(client, 'q', IQT_ITEM_CONTRAST_PARAM, IQ_IOC_GET_CONTRAST, isp_id)?)?),
        "iq_edge" => Ok(serde_json::to_value(get_struct::<IqtEdgeParam>(client, 'q', IQT_ITEM_EDGE_PARAM, IQ_IOC_GET_EDGE, isp_id)?)?),
        "iq_3dnr" => Ok(serde_json::to_value(get_struct::<Iqt3dnrParam>(client, 'q', IQT_ITEM_3DNR_PARAM, IQ_IOC_GET_3DNR, isp_id)?)?),
        "iq_3dnr_misc" => Ok(serde_json::to_value(get_struct::<Iqt3dnrMiscParam>(client, 'q', IQT_ITEM_3DNR_MISC_PARAM, IQ_IOC_GET_3DNR_MISC, isp_id)?)?),
        "iq_pfr" => Ok(serde_json::to_value(get_struct::<IqtPfrParam>(client, 'q', IQT_ITEM_PFR_PARAM, IQ_IOC_GET_PFR, isp_id)?)?),
        "iq_wdr" => Ok(wdr_to_json(&get_struct::<IqtWdrParamRaw>(client, 'q', IQT_ITEM_WDR_PARAM, IQ_IOC_GET_WDR, isp_id)?)),
        "iq_wdr_enh" => Ok(serde_json::to_value(get_struct::<IqtWdrEnhParam>(client, 'q', IQT_ITEM_WDR_ENH_PARAM, IQ_IOC_GET_WDR_ENH, isp_id)?)?),
        "iq_defog" => Ok(serde_json::to_value(get_struct::<IqtDefogParam>(client, 'q', IQT_ITEM_DEFOG_PARAM, IQ_IOC_GET_DEFOG, isp_id)?)?),
        "iq_shdr" => Ok(serde_json::to_value(get_struct::<IqtShdrParam>(client, 'q', IQT_ITEM_SHDR_PARAM, IQ_IOC_GET_SHDR, isp_id)?)?),
        "iq_post_sharpen_2" => Ok(serde_json::to_value(get_struct::<IqtPostSharpen2Param>(client, 'q', IQT_ITEM_POST_SHARPEN_2_PARAM, IQ_IOC_GET_POST_SHARPEN_2, isp_id)?)?),
        "iq_cst" => Ok(serde_json::to_value(get_struct::<IqtCstParam>(client, 'q', IQT_ITEM_CST_PARAM, IQ_IOC_GET_CST, isp_id)?)?),
        "iq_ycurve" => Ok(serde_json::to_value(get_struct::<IqtYcurveParam>(client, 'q', IQT_ITEM_YCURVE_PARAM, IQ_IOC_GET_YCURVE, isp_id)?)?),
        "iq_tone" => Ok(tone_to_json(&get_struct::<IqtToneParamRaw>(client, 'q', IQT_ITEM_TONE_PARAM, IQ_IOC_GET_TONE, isp_id)?)),
        "iq_bnr" => Ok(serde_json::to_value(get_struct::<IqtBnrParam>(client, 'q', IQT_ITEM_BNR_PARAM, IQ_IOC_GET_BNR_PARAM, isp_id)?)?),
        "iq_dne" => Ok(dne_to_json(&get_struct::<IqtDneParamRaw>(client, 'q', IQT_ITEM_DNE_PARAM, IQ_IOC_GET_DNE_PARAM, isp_id)?)),
        "iq_smooth" => Ok(serde_json::to_value(get_struct::<IqtSmoothParam>(client, 'q', IQT_ITEM_SMOOTH_PARAM, IQ_IOC_GET_SMOOTH_PARAM, isp_id)?)?),
        "af_retrigger" => bail!("af_retrigger 是只写触发模块"),
        _ => bail!("未知模块 '{}'，请运行 Novatek-AI-ISPTool list-modules 查看可用模块", module),
    }
}

/// 递归合并 JSON patch。支持用数字键对象做数组局部更新，如 {"auto_param":{"0":{"c_con":145}}}。
pub fn apply_patch(target: &mut Value, patch: &Value, path: &str, diffs: &mut Map<String, Value>) -> Result<()> {
    match (target, patch) {
        (Value::Object(t_map), Value::Object(p_map)) => {
            for (k, pv) in p_map {
                let Some(tv) = t_map.get_mut(k) else {
                    bail!("未知字段: {}{}", path, k);
                };
                let next_path = format!("{}{}.", path, k);
                apply_patch(tv, pv, &next_path, diffs)?;
            }
        }
        (Value::Array(t_arr), Value::Object(p_map)) => {
            for (k, pv) in p_map {
                let idx: usize = k.parse().with_context(|| format!("数组索引非法: {}{}", path, k))?;
                let Some(tv) = t_arr.get_mut(idx) else {
                    bail!("数组索引越界: {}{} (len={})", path, idx, t_arr.len());
                };
                let next_path = format!("{}[{}].", path.trim_end_matches('.'), idx);
                apply_patch(tv, pv, &next_path, diffs)?;
            }
        }
        (tv, pv) => {
            if *tv != *pv {
                let key = path.trim_end_matches('.').to_string();
                diffs.insert(key, json!({ "before": tv.clone(), "after": pv.clone() }));
                *tv = pv.clone();
            }
        }
    }
    Ok(())
}

fn check_range(name: &str, v: i64, lo: i64, hi: i64) -> Result<()> {
    if v < lo || v > hi {
        bail!("参数 {}={} 超出安全范围 {}..={}", name, v, lo, hi);
    }
    Ok(())
}

/// 把 `auto_param[0].c_con` 归一化为 `auto_param[].c_con` 匹配 SDK 头文件生成的范围表
fn normalize_range_key(k: &str) -> String {
    let mut out = String::with_capacity(k.len());
    let mut in_bracket = false;
    for ch in k.chars() {
        if ch == '[' {
            in_bracket = true;
            out.push('[');
        } else if ch == ']' {
            in_bracket = false;
            out.push(']');
        } else if !in_bracket {
            out.push(ch);
        }
    }
    out
}

fn validate_ranges(diffs: &Map<String, Value>, ranges: &[(&str, i64, i64)]) -> Result<()> {
    for (k, entry) in diffs {
        let norm = normalize_range_key(k);
        if let Some((_, lo, hi)) = ranges.iter().find(|r| r.0 == norm) {
            let after = &entry["after"];
            if let Some(v) = after.as_i64() {
                check_range(k, v, *lo, *hi)?;
            } else if let Some(arr) = after.as_array() {
                for (i, item) in arr.iter().enumerate() {
                    if let Some(v) = item.as_i64() {
                        check_range(&format!("{}[{}]", k, i), v, *lo, *hi)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn patch_struct<T>(
    client: &mut IspClient,
    isp_id: u32,
    module: &str,
    group: char,
    item: usize,
    set_ioc: u32,
    patch: &Value,
    ranges: &[(&str, i64, i64)],
    diffs: &mut Map<String, Value>,
) -> Result<()>
where
    T: WireStruct + serde::de::DeserializeOwned,
{
    let mut v = get_module(client, isp_id, module)?;
    apply_patch(&mut v, patch, "", diffs)?;
    validate_ranges(diffs, ranges)?;
    let s: T = serde_json::from_value(v)?;
    set_struct(client, group, item, set_ioc, &s)
}

pub fn set_module(
    client: &mut IspClient,
    isp_id: u32,
    module: &str,
    patch: &Value,
    wait_frames: u32,
) -> Result<Value> {
    let p_obj = patch.as_object().context("参数 patch 必须是 JSON 对象")?;
    let mut diffs = Map::new();

    match module {
        "ui" => {
            let map: &[(&str, usize, u32, i64, i64)] = &[
                ("nr_lv", IQT_ITEM_NR_LV, IQ_IOC_SET_NR_LV, 0, 200),
                ("sharpness_lv", IQT_ITEM_SHARPNESS_LV, IQ_IOC_SET_SHARPNESS_LV, 0, 200),
                ("saturation_lv", IQT_ITEM_SATURATION_LV, IQ_IOC_SET_SATURATION_LV, 0, 200),
                ("contrast_lv", IQT_ITEM_CONTRAST_LV, IQ_IOC_SET_CONTRAST_LV, 0, 200),
                ("brightness_lv", IQT_ITEM_BRIGHTNESS_LV, IQ_IOC_SET_BRIGHTNESS_LV, 0, 200),
                ("night_mode", IQT_ITEM_NIGHT_MODE, IQ_IOC_SET_NIGHT_MODE, 0, 1),
                ("ycc_format", IQT_ITEM_YCC_FORMAT, IQ_IOC_SET_YCC_FORMAT, 0, 2),
                ("image_effect", IQT_ITEM_IMAGEEFFECT, IQ_IOC_SET_IMAGEEFFECT, 0, 15),
                ("hue_shift", IQT_ITEM_HUE_SHIFT, IQ_IOC_SET_HUE_SHIFT, 0, 360),
                ("tone_lv", IQT_ITEM_TONE_LV, IQ_IOC_SET_TONE_LV, 0, 200),
                ("3dnr_lv", IQT_ITEM_3DNR_LV, IQ_IOC_SET_3DNR_LV, 0, 200),
                ("gamma_lv", IQT_ITEM_GAMMA_LV, IQ_IOC_SET_GAMMA_LV, 0, 200),
            ];
            let before = get_module(client, isp_id, "ui")?;
            for (k, pv) in p_obj {
                let Some(&(name, item, set_ioc, lo, hi)) = map.iter().find(|e| e.0 == k.as_str()) else {
                    bail!("ui 模块未知字段: {}", k);
                };
                let val = pv.as_i64().with_context(|| format!("{} 必须是整数", name))?;
                check_range(name, val, lo, hi)?;
                set_ui_level(client, isp_id, item, set_ioc, val as i32)?;
                diffs.insert(name.to_string(), json!({ "before": before[name], "after": val }));
            }
        }
        // AE
        "ae_ev" => {
            let val = p_obj.get("ev").and_then(Value::as_i64).context("需要整数键 ev (0..=32)")?;
            check_range("ev", val, 0, 32)?;
            let before = get_module(client, isp_id, "ae_ev")?;
            client.size_tables.check('e', AET_ITEM_EV, 8)?;
            client.ioctl_set(AE_IOC_SET_EV, &IsptUiLevel { id: isp_id, value: val as i32 }.to_bytes())?;
            diffs.insert("ev".to_string(), json!({ "before": before["ev"], "after": val }));
        }
        "ae_frequency" => patch_struct::<AetFrequencyMode>(client, isp_id, module, 'e', AET_ITEM_FREQUENCY, AE_IOC_SET_FREQUENCY, patch, RANGES_AET_FREQUENCY_MODE, &mut diffs)?,
        "ae_meter" => patch_struct::<AetMeterMode>(client, isp_id, module, 'e', AET_ITEM_METER, AE_IOC_SET_METER, patch, RANGES_AET_METER_MODE, &mut diffs)?,
        "ae_expect_lum" => patch_struct::<AetExpectLum>(client, isp_id, module, 'e', AET_ITEM_EXPECT_LUM, AE_IOC_SET_EXPECT_LUM, patch, RANGES_AET_EXPECT_LUM, &mut diffs)?,
        "ae_la_clamp" => patch_struct::<AetLaClamp>(client, isp_id, module, 'e', AET_ITEM_LA_CLAMP, AE_IOC_SET_LA_CLAMP, patch, RANGES_AET_LA_CLAMP, &mut diffs)?,
        "ae_overexp" => patch_struct::<AetOverExposure>(client, isp_id, module, 'e', AET_ITEM_OVER_EXPOSURE, AE_IOC_SET_OVER_EXPOSURE, patch, RANGES_AET_OVER_EXPOSURE, &mut diffs)?,
        "ae_convergence" => patch_struct::<AetConvergence>(client, isp_id, module, 'e', AET_ITEM_CONVERGENCE, AE_IOC_SET_CONVERGENCE, patch, RANGES_AET_CONVERGENCE, &mut diffs)?,
        "ae_curve_gen_movie" => patch_struct::<AetCurveGenMovie>(client, isp_id, module, 'e', AET_ITEM_CURVE_GEN_MOVIE, AE_IOC_SET_CURVE_GEN_MOVIE, patch, RANGES_AET_CURVE_GEN_MOVIE, &mut diffs)?,
        "ae_curve_gen_photo" => patch_struct::<AetCurveGenPhoto>(client, isp_id, module, 'e', AET_ITEM_CURVE_GEN_PHOTO, AE_IOC_SET_CURVE_GEN_PHOTO, patch, RANGES_AET_CURVE_GEN_PHOTO, &mut diffs)?,
        "ae_meter_win" => patch_struct::<AetMeterWindow>(client, isp_id, module, 'e', AET_ITEM_METER_WIN, AE_IOC_SET_METER_WIN, patch, RANGES_AET_METER_WINDOW, &mut diffs)?,
        "ae_lum_gamma" => patch_struct::<AetLumGamma>(client, isp_id, module, 'e', AET_ITEM_LUM_GAMMA, AE_IOC_SET_LUM_GAMMA, patch, RANGES_AET_LUM_GAMMA, &mut diffs)?,
        "ae_shdr" => patch_struct::<AetShdr>(client, isp_id, module, 'e', AET_ITEM_SHDR, AE_IOC_SET_SHDR, patch, RANGES_AET_SHDR, &mut diffs)?,
        "ae_smart_ir" => patch_struct::<AetSmartIr>(client, isp_id, module, 'e', AET_ITEM_SMART_IR, AE_IOC_SET_SMART_IR, patch, RANGES_AET_SMART_IR, &mut diffs)?,
        "ae_expt_bound" => patch_struct::<AetExptBound>(client, isp_id, module, 'e', AET_ITEM_EXPT_BOUND, AE_IOC_SET_EXPT_BOUND, patch, RANGES_AET_EXPT_BOUND, &mut diffs)?,
        "ae_gain_bound" => patch_struct::<AetGainBound>(client, isp_id, module, 'e', AET_ITEM_GAIN_BOUND, AE_IOC_SET_GAIN_BOUND, patch, RANGES_AET_GAIN_BOUND, &mut diffs)?,
        "ae_manual" => {
            let mut cur: AetManual = get_struct(client, 'e', AET_ITEM_MANUAL, AE_IOC_GET_MANUAL, isp_id)?;
            let mut v = serde_json::to_value(cur.manual)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            validate_ranges(&diffs, RANGES_AET_MANUAL)?;
            cur.manual = serde_json::from_value(v)?;
            check_range("mode", cur.manual.mode as i64, 0, 2)?;
            set_struct(client, 'e', AET_ITEM_MANUAL, AE_IOC_SET_MANUAL, &cur)?;
        }
        // AWB
        "awb_scene" => {
            let val = p_obj.get("scene").and_then(Value::as_i64).context("需要整数键 scene (0..=11)")?;
            check_range("scene", val, 0, 11)?;
            let before = get_module(client, isp_id, "awb_scene")?;
            client.size_tables.check('w', AWBT_ITEM_SCENE, 8)?;
            client.ioctl_set(AWB_IOC_SET_SCENE, &IsptUiLevel { id: isp_id, value: val as i32 }.to_bytes())?;
            diffs.insert("scene".to_string(), json!({ "before": before["scene"], "after": val }));
        }
        "awb_ratio" => {
            let mut cur: AwbtWbRatio = get_struct(client, 'w', AWBT_ITEM_WB_RATIO, AWB_IOC_GET_USER_RATIO, isp_id)?;
            if let Some(rv) = p_obj.get("r") {
                let r = rv.as_i64().context("r 必须是整数")?;
                check_range("r", r, 50, 400)?;
                diffs.insert("r".to_string(), json!({ "before": cur.r, "after": r }));
                cur.r = r as u32;
            }
            if let Some(bv) = p_obj.get("b") {
                let b = bv.as_i64().context("b 必须是整数")?;
                check_range("b", b, 50, 400)?;
                diffs.insert("b".to_string(), json!({ "before": cur.b, "after": b }));
                cur.b = b as u32;
            }
            set_struct(client, 'w', AWBT_ITEM_WB_RATIO, AWB_IOC_SET_USER_RATIO, &cur)?;
        }
        "awb_ca_th" => patch_struct::<AwbtCaTh>(client, isp_id, module, 'w', AWBT_ITEM_CA_TH, AWB_IOC_SET_CA_TH, patch, RANGES_AWBT_CA_TH, &mut diffs)?,
        "awb_th" => patch_struct::<AwbtTh>(client, isp_id, module, 'w', AWBT_ITEM_TH, AWB_IOC_SET_TH, patch, RANGES_AWBT_TH, &mut diffs)?,
        "awb_lv" => patch_struct::<AwbtLv>(client, isp_id, module, 'w', AWBT_ITEM_LV, AWB_IOC_SET_LV, patch, RANGES_AWBT_LV, &mut diffs)?,
        "awb_ct_weight" => patch_struct::<AwbtCtWeight>(client, isp_id, module, 'w', AWBT_ITEM_CT_WEIGHT, AWB_IOC_SET_CT_WEIGHT, patch, RANGES_AWBT_CT_WEIGHT, &mut diffs)?,
        "awb_target" => patch_struct::<AwbtTarget>(client, isp_id, module, 'w', AWBT_ITEM_TARGET, AWB_IOC_SET_TARGET, patch, RANGES_AWBT_TARGET, &mut diffs)?,
        "awb_ct_info" => patch_struct::<AwbtCtInfo>(client, isp_id, module, 'w', AWBT_ITEM_CT_INFO, AWB_IOC_SET_CT_INFO, patch, RANGES_AWBT_CT_INFO, &mut diffs)?,
        "awb_mwb_gain" => patch_struct::<AwbtMwbGain>(client, isp_id, module, 'w', AWBT_ITEM_MWB_GAIN, AWB_IOC_SET_MWB_GAIN, patch, RANGES_AWBT_MWB_GAIN, &mut diffs)?,
        "awb_converge" => patch_struct::<AwbtConverge>(client, isp_id, module, 'w', AWBT_ITEM_CONVERGE, AWB_IOC_SET_CONVERGE, patch, RANGES_AWBT_CONVERGE, &mut diffs)?,
        "awb_expand_block" => patch_struct::<AwbtExpandBlock>(client, isp_id, module, 'w', AWBT_ITEM_EXPAND_BLOCK, AWB_IOC_SET_EXPAND_BLOCK, patch, RANGES_AWBT_EXPAND_BLOCK, &mut diffs)?,
        "awb_luma_weight" => patch_struct::<AwbtLumaWeight>(client, isp_id, module, 'w', AWBT_ITEM_LUMA_WEIGHT, AWB_IOC_SET_LUMA_WEIGHT, patch, RANGES_AWBT_LUMA_WEIGHT, &mut diffs)?,
        "awb_gray_world" => patch_struct::<AwbtGrayWorldEnable>(client, isp_id, module, 'w', AWBT_ITEM_GRAY_WORLD_ENABLE, AWB_IOC_SET_GRAY_WORLD_ENABLE, patch, RANGES_AWBT_GRAY_WORLD_ENABLE, &mut diffs)?,
        "awb_manual" => {
            let mut cur: AwbtManual = get_struct(client, 'w', AWBT_ITEM_MANUAL, AWB_IOC_GET_MANUAL, isp_id)?;
            let mut v = serde_json::to_value(cur.manual)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            cur.manual = serde_json::from_value(v)?;
            check_range("en", cur.manual.en as i64, 0, 1)?;
            set_struct(client, 'w', AWBT_ITEM_MANUAL, AWB_IOC_SET_MANUAL, &cur)?;
        }
        // AF
        "af_enable" => patch_struct::<AftEnable>(client, isp_id, module, 'f', AFT_ITEM_ENABLE, AF_IOC_SET_ENABLE, patch, RANGES_AFT_ENABLE, &mut diffs)?,
        "af_alg_method" => patch_struct::<AftAlgMethod>(client, isp_id, module, 'f', AFT_ITEM_ALG_METHOD, AF_IOC_SET_ALG_METHOD, patch, RANGES_AFT_ALG_METHOD, &mut diffs)?,
        "af_shot_mode" => patch_struct::<AftShotMode>(client, isp_id, module, 'f', AFT_ITEM_SHOT_MODE, AF_IOC_SET_SHOT_MODE, patch, RANGES_AFT_SHOT_MODE, &mut diffs)?,
        "af_search_dir" => patch_struct::<AftSearchDir>(client, isp_id, module, 'f', AFT_ITEM_SEARCH_DIR, AF_IOC_SET_SEARCH_DIR, patch, RANGES_AFT_SEARCH_DIR, &mut diffs)?,
        "af_skip_frame" => patch_struct::<AftSkipFrame>(client, isp_id, module, 'f', AFT_ITEM_SKIP_FRAME, AF_IOC_SET_SKIP_FRAME, patch, RANGES_AFT_SKIP_FRAME, &mut diffs)?,
        "af_thres" => patch_struct::<AftThres>(client, isp_id, module, 'f', AFT_ITEM_THRES, AF_IOC_SET_THRES, patch, RANGES_AFT_THRES, &mut diffs)?,
        "af_step_size" => patch_struct::<AftStepSize>(client, isp_id, module, 'f', AFT_ITEM_STEP_SIZE, AF_IOC_SET_STEP_SIZE, patch, RANGES_AFT_STEP_SIZE, &mut diffs)?,
        "af_max_count" => patch_struct::<AftMaxCount>(client, isp_id, module, 'f', AFT_ITEM_MAX_COUNT, AF_IOC_SET_MAX_COUNT, patch, RANGES_AFT_MAX_COUNT, &mut diffs)?,
        "af_win_weight" => patch_struct::<AftWinWeight>(client, isp_id, module, 'f', AFT_ITEM_WIN_WEIGHT, AF_IOC_SET_WIN_WEIGHT, patch, RANGES_AFT_WIN_WEIGHT, &mut diffs)?,
        "af_retrigger" => {
            let v = p_obj.get("retrigger").and_then(Value::as_i64).unwrap_or(1) as i32;
            let req = AftRetrigger { id: isp_id, retrigger: v };
            set_struct(client, 'f', AFT_ITEM_RETRIGGER, AF_IOC_SET_RETRIGGER, &req)?;
            diffs.insert("retrigger".to_string(), json!({ "before": 0, "after": v }));
        }
        // IQ
        "iq_ob" => patch_struct::<IqtObParam>(client, isp_id, module, 'q', IQT_ITEM_OB_PARAM, IQ_IOC_SET_OB, patch, RANGES_IQT_OB_PARAM, &mut diffs)?,
        "iq_nr" => patch_struct::<IqtNrParam>(client, isp_id, module, 'q', IQT_ITEM_NR_PARAM, IQ_IOC_SET_NR, patch, RANGES_IQT_NR_PARAM, &mut diffs)?,
        "iq_cfa" => patch_struct::<IqtCfaParam>(client, isp_id, module, 'q', IQT_ITEM_CFA_PARAM, IQ_IOC_SET_CFA, patch, RANGES_IQT_CFA_PARAM, &mut diffs)?,
        "iq_lca" => patch_struct::<IqtLcaParam>(client, isp_id, module, 'q', IQT_ITEM_LCA_PARAM, IQ_IOC_SET_LCA, patch, RANGES_IQT_LCA_PARAM, &mut diffs)?,
        "iq_gamma" => {
            let mut v = get_module(client, isp_id, module)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            let s = gamma_from_json(&v)?;
            set_struct(client, 'q', IQT_ITEM_GAMMA_PARAM, IQ_IOC_SET_GAMMA, &s)?;
        }
        "iq_ccm" => patch_struct::<IqtCcmParam>(client, isp_id, module, 'q', IQT_ITEM_CCM_PARAM, IQ_IOC_SET_CCM, patch, RANGES_IQT_CCM_PARAM, &mut diffs)?,
        "iq_color" => patch_struct::<IqtColorParam>(client, isp_id, module, 'q', IQT_ITEM_COLOR_PARAM, IQ_IOC_SET_COLOR, patch, RANGES_IQT_COLOR_PARAM, &mut diffs)?,
        "iq_contrast" => patch_struct::<IqtContrastParam>(client, isp_id, module, 'q', IQT_ITEM_CONTRAST_PARAM, IQ_IOC_SET_CONTRAST, patch, RANGES_IQT_CONTRAST_PARAM, &mut diffs)?,
        "iq_edge" => patch_struct::<IqtEdgeParam>(client, isp_id, module, 'q', IQT_ITEM_EDGE_PARAM, IQ_IOC_SET_EDGE, patch, RANGES_IQT_EDGE_PARAM, &mut diffs)?,
        "iq_3dnr" => patch_struct::<Iqt3dnrParam>(client, isp_id, module, 'q', IQT_ITEM_3DNR_PARAM, IQ_IOC_SET_3DNR, patch, RANGES_IQT_3DNR_PARAM, &mut diffs)?,
        "iq_3dnr_misc" => patch_struct::<Iqt3dnrMiscParam>(client, isp_id, module, 'q', IQT_ITEM_3DNR_MISC_PARAM, IQ_IOC_SET_3DNR_MISC, patch, RANGES_IQT_3DNR_MISC_PARAM, &mut diffs)?,
        "iq_pfr" => patch_struct::<IqtPfrParam>(client, isp_id, module, 'q', IQT_ITEM_PFR_PARAM, IQ_IOC_SET_PFR, patch, RANGES_IQT_PFR_PARAM, &mut diffs)?,
        "iq_wdr" => {
            let mut v = get_module(client, isp_id, module)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            validate_ranges(&diffs, RANGES_IQT_WDR_PARAM)?;
            let s = wdr_from_json(&v)?;
            set_struct(client, 'q', IQT_ITEM_WDR_PARAM, IQ_IOC_SET_WDR, &s)?;
        }
        "iq_wdr_enh" => patch_struct::<IqtWdrEnhParam>(client, isp_id, module, 'q', IQT_ITEM_WDR_ENH_PARAM, IQ_IOC_SET_WDR_ENH, patch, RANGES_IQT_WDR_ENH_PARAM, &mut diffs)?,
        "iq_defog" => patch_struct::<IqtDefogParam>(client, isp_id, module, 'q', IQT_ITEM_DEFOG_PARAM, IQ_IOC_SET_DEFOG, patch, RANGES_IQT_DEFOG_PARAM, &mut diffs)?,
        "iq_shdr" => patch_struct::<IqtShdrParam>(client, isp_id, module, 'q', IQT_ITEM_SHDR_PARAM, IQ_IOC_SET_SHDR, patch, RANGES_IQT_SHDR_PARAM, &mut diffs)?,
        "iq_post_sharpen_2" => patch_struct::<IqtPostSharpen2Param>(client, isp_id, module, 'q', IQT_ITEM_POST_SHARPEN_2_PARAM, IQ_IOC_SET_POST_SHARPEN_2, patch, RANGES_IQT_POST_SHARPEN_2_PARAM, &mut diffs)?,
        "iq_cst" => patch_struct::<IqtCstParam>(client, isp_id, module, 'q', IQT_ITEM_CST_PARAM, IQ_IOC_SET_CST, patch, RANGES_IQT_CST_PARAM, &mut diffs)?,
        "iq_ycurve" => patch_struct::<IqtYcurveParam>(client, isp_id, module, 'q', IQT_ITEM_YCURVE_PARAM, IQ_IOC_SET_YCURVE, patch, RANGES_IQT_YCURVE_PARAM, &mut diffs)?,
        "iq_tone" => {
            let mut v = get_module(client, isp_id, module)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            let s = tone_from_json(&v)?;
            set_struct(client, 'q', IQT_ITEM_TONE_PARAM, IQ_IOC_SET_TONE, &s)?;
        }
        "iq_bnr" => patch_struct::<IqtBnrParam>(client, isp_id, module, 'q', IQT_ITEM_BNR_PARAM, IQ_IOC_SET_BNR_PARAM, patch, RANGES_IQT_BNR_PARAM, &mut diffs)?,
        "iq_dne" => {
            let mut v = get_module(client, isp_id, module)?;
            apply_patch(&mut v, patch, "", &mut diffs)?;
            validate_ranges(&diffs, RANGES_IQT_DNE_PARAM)?;
            let s = dne_from_json(&v)?;
            set_struct(client, 'q', IQT_ITEM_DNE_PARAM, IQ_IOC_SET_DNE_PARAM, &s)?;
        }
        "iq_smooth" => patch_struct::<IqtSmoothParam>(client, isp_id, module, 'q', IQT_ITEM_SMOOTH_PARAM, IQ_IOC_SET_SMOOTH_PARAM, patch, RANGES_IQT_SMOOTH_PARAM, &mut diffs)?,
        "histo" | "ae_status" | "awb_status" | "af_exec_status" | "af_va_sta" => bail!("{} 是只读状态模块", module),
        _ => bail!("未知模块 '{}'", module),
    }

    if wait_frames > 0 {
        client.wait_vd(isp_id, wait_frames)?;
    }

    Ok(json!({
        "module": module,
        "changed_count": diffs.len(),
        "changes": diffs,
        "waited_frames": wait_frames,
    }))
}
