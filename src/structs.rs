use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::mem::size_of;

// 由 SDK 头文件生成的新增模块结构体
pub use crate::structs_gen::*;

pub const ISP_ID_MAX_NUM: usize = 5;
pub const ISP_SEN_MFRAME_MAX_NUM: usize = 2;
pub const ISP_SEN_NAME_LEN: usize = 32;
pub const ISP_YUV_OUT_CH: usize = 6;

pub const AE_WIN_NUM: usize = 64;
pub const AE_HIST_NUM: usize = 64;
pub const AEALG_DYNAMIC_LV_NUM: usize = 21;
pub const AWB_TUNING_TARGET_MAX: usize = 6;

pub const IQ_GAIN_ID_MAX_NUM: usize = 16;
pub const IQ_COLOR_ID_MAX_NUM: usize = 5;
pub const IQ_GAMMA_ID_MAX_NUM: usize = 5;
pub const IQ_TONE_ID_MAX_NUM: usize = 5;

pub const IQ_OB_LEN: usize = 4;
pub const IQ_NR_OUTL_LEN: usize = 5;
pub const IQ_NR_TH_NUM: usize = 6;
pub const IQ_NR_TH_LUT: usize = 17;
pub const IQ_NR_FILTER_NUM: usize = 3;
pub const IQ_TONE_INPUT_YV_BLD_NUM: usize = 9;
pub const IQ_TONE_LEFT_NUM: usize = 65;
pub const IQ_TONE_RIGHT_NUM: usize = 17;
pub const IQ_GAMMA_LEN: usize = 129;
pub const IQ_CCM_LEN: usize = 9;
pub const IQ_CCM_HUETAB_LEN: usize = 24;
pub const IQ_CCM_SATTAB_LEN: usize = 24;
pub const IQ_CCM_INTTAB_LEN: usize = 24;
pub const IQ_COLOR_FSTAB_LEN: usize = 16;
pub const IQ_COLOR_FDTAB_LEN: usize = 16;
pub const IQ_COLOR_CCON_LEN: usize = 17;
pub const IQ_CONTRAST_LCE_LEN: usize = 9;
pub const IQ_EDGE_LUT_LEN: usize = 16;
pub const IQ_EDGE_HUE_NUM: usize = 24;
pub const IQ_EDGE_OBJECT_NUM: usize = 3;
pub const IQ_3DNR_OBJECT_NUM: usize = 3;
pub const IQ_3DNR_TF0_OBJECT_NUM: usize = 2;
pub const IQ_3DNR_PENALTY_LEN: usize = 8;
pub const IQ_3DNR_SWITCH_LEN: usize = 8;
pub const IQ_3DNR_BASE_LEN: usize = 8;
pub const IQ_3DNR_COEFA_LEN: usize = 8;
pub const IQ_3DNR_COEFB_LEN: usize = 8;
pub const IQ_3DNR_STD_LEN: usize = 8;
pub const IQ_3DNR_TH_NUM: usize = 2;
pub const IQ_3DNR_NODE_NUM: usize = 2;
pub const IQ_3DNR_RATIO_NUM: usize = 2;
pub const IQ_3DNR_FREQ_NUM: usize = 4;
pub const IQ_3DNR_F3_LUT_LEN: usize = 8;
pub const IQ_3DNR_F4_LUT_LEN: usize = 8;
pub const IQ_3DNR_LUMA_LEN: usize = 8;
pub const IQ_3DNR_MS_ADJ_TH_NUM: usize = 5;
pub const IQ_WDR_LEFT_NUM: usize = 65;
pub const IQ_WDR_RIGHT_NUM: usize = 17;
pub const IQ_DNE_LE_LUT_L: usize = 65;
pub const IQ_DNE_LE_LUT_R: usize = 17;
pub const IQ_DNE_BLEND_LUT_LEN: usize = 17;

// Helper trait for safe byte-slice conversions matching ARM32 little-endian layout.
// Note: all structs below contain only fixed-width integer primitives (no pointers/usize),
// and their sizes/offsets are compile-time asserted against ARM32 GCC output.
pub trait WireStruct: Sized + Copy {
    fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != size_of::<Self>() {
            bail!(
                "字节长度错误: 收到 {}, 预期 {} ({})",
                bytes.len(),
                size_of::<Self>(),
                std::any::type_name::<Self>()
            );
        }
        let mut out = std::mem::MaybeUninit::<Self>::zeroed();
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out.as_mut_ptr() as *mut u8, size_of::<Self>());
            Ok(out.assume_init())
        }
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; size_of::<Self>()];
        unsafe {
            std::ptr::copy_nonoverlapping(self as *const Self as *const u8, out.as_mut_ptr(), size_of::<Self>());
        }
        out
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct USize {
    pub w: u32,
    pub h: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ISize {
    pub w: i32,
    pub h: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IspFuncInfo {
    pub sie_valid: i32,
    pub ipp_valid: i32,
    pub ae_valid: i32,
    pub af_valid: i32,
    pub awb_valid: i32,
    pub defog_valid: i32,
    pub shdr_valid: i32,
    pub wdr_valid: i32,
    pub yuv_out_ch: [USize; ISP_YUV_OUT_CH],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IsptFunc {
    pub id: u32,
    pub func_info: IspFuncInfo,
    pub valid: i32,
}
impl WireStruct for IsptFunc {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct IsptSensorInfo {
    pub name: [[u8; ISP_SEN_NAME_LEN]; ISP_ID_MAX_NUM],
    pub src_id_mask: [u32; ISP_ID_MAX_NUM],
    pub ipp_id_table: [u32; ISP_ID_MAX_NUM],
    pub valid: i32,
}
impl WireStruct for IsptSensorInfo {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IsptUiLevel {
    pub id: u32,
    pub value: i32,
}
impl WireStruct for IsptUiLevel {}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AeStatusInfo {
    pub lv: u32,
    pub lv_base: u32,
    pub ev: u64,
    pub ev_base: u32,
    pub lum: u32,
    pub hist_lum: u32,
    pub expotime: [u32; ISP_SEN_MFRAME_MAX_NUM],
    pub iso_gain: [u32; ISP_SEN_MFRAME_MAX_NUM],
    pub expect_lum: u32,
    pub overexp_adj: u32,
    pub fps: u32,
    pub state_adj: u32,
    pub overexp_cnt: u32,
    pub mf_num: u32,
    pub la_data: [[u32; AE_WIN_NUM]; ISP_SEN_MFRAME_MAX_NUM],
    pub hist_data: [[u32; AE_HIST_NUM]; ISP_SEN_MFRAME_MAX_NUM],
    pub aperture: u32,
    pub sensor_gain: [u32; ISP_SEN_MFRAME_MAX_NUM],
    pub dgain: [u32; ISP_SEN_MFRAME_MAX_NUM],
}
impl Default for AeStatusInfo {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct AetStatusInfo {
    pub id: u32,
    pub _pad0: u32, // ARM32 8-byte alignment for UINT64 inside AeStatusInfo
    pub status_info: AeStatusInfo,
}
impl WireStruct for AetStatusInfo {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AeExpectLum {
    pub lum_mov: u32,
    pub lum_photo: u32,
    pub tab_ratio_mov: [u32; AEALG_DYNAMIC_LV_NUM],
    pub tab_ratio_photo: [u32; AEALG_DYNAMIC_LV_NUM],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AetExpectLum {
    pub id: u32,
    pub expect_lum: AeExpectLum,
}
impl WireStruct for AetExpectLum {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AeOverExposure {
    pub enable: u32,
    pub lum: u32,
    pub speed: u32,
    pub tab_ratio: [u32; AEALG_DYNAMIC_LV_NUM],
    pub tab_thr_mov: [u32; AEALG_DYNAMIC_LV_NUM],
    pub tab_thr_photo: [u32; AEALG_DYNAMIC_LV_NUM],
    pub tab_maxcnt: [u32; AEALG_DYNAMIC_LV_NUM],
    pub tab_mincnt: [u32; AEALG_DYNAMIC_LV_NUM],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AetOverExposure {
    pub id: u32,
    pub over_exposure: AeOverExposure,
}
impl WireStruct for AetOverExposure {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AeBoundary {
    pub h: u32,
    pub l: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AeConvergence {
    pub skip_frame: u32,
    pub speed: u32,
    pub range_conv: AeBoundary,
    pub freeze_en: u32,
    pub freeze_cyc: u32,
    pub freeze_thr: u32,
    pub slowshoot_en: u32,
    pub slowshoot_range: u32,
    pub slowshoot_thr: u32,
    pub stable_counter: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AetConvergence {
    pub id: u32,
    pub convergence: AeConvergence,
}
impl WireStruct for AetConvergence {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AeManual {
    pub mode: u32,
    pub expotime: u32,
    pub iso_gain: u32,
    pub aperture: u32,
    pub totalgain: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AetManual {
    pub id: u32,
    pub _pad0: u32, // ARM32 8-byte alignment for UINT64 totalgain
    pub manual: AeManual,
}
impl WireStruct for AetManual {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbStatus {
    pub cur_r_gain: u32,
    pub cur_g_gain: u32,
    pub cur_b_gain: u32,
    pub cur_ct: u32,
    pub cur_cx: u32,
    pub mode: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbtStatus {
    pub id: u32,
    pub status: AwbStatus,
}
impl WireStruct for AwbtStatus {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbtWbRatio {
    pub id: u32,
    pub r: u32,
    pub b: u32,
}
impl WireStruct for AwbtWbRatio {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbManual {
    pub en: i32,
    pub r_gain: u32,
    pub g_gain: u32,
    pub b_gain: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbtManual {
    pub id: u32,
    pub manual: AwbManual,
}
impl WireStruct for AwbtManual {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbTarget {
    pub cx: [i32; AWB_TUNING_TARGET_MAX],
    pub rg_ratio: [i32; AWB_TUNING_TARGET_MAX],
    pub bg_ratio: [i32; AWB_TUNING_TARGET_MAX],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbtTarget {
    pub id: u32,
    pub target: AwbTarget,
}
impl WireStruct for AwbtTarget {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbConverge {
    pub skip_frame: u32,
    pub speed: u32,
    pub tolerance: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct AwbtConverge {
    pub id: u32,
    pub converge: AwbConverge,
}
impl WireStruct for AwbtConverge {}

// ---------------- IQ structs ----------------

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqObTuneParam {
    pub cofs: [u32; IQ_OB_LEN],
    pub cofs_1: [u32; IQ_OB_LEN],
    pub cofs_2: [u32; IQ_OB_LEN],
    pub avg_gain: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtObParam {
    pub id: u32,
    pub enable: i32,
    pub avg_enable: i32,
    pub mode: u32,
    pub manual_param: IqObTuneParam,
    pub auto_param: [IqObTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtObParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqNrTuneParam {
    pub outl_ord_protect_th: u16,
    pub outl_ord_blend_w: u8,
    pub outl_avg_mode: i32,
    pub outl_sel: u32,
    pub outl_bright_th: [u16; IQ_NR_OUTL_LEN],
    pub outl_dark_th: [u16; IQ_NR_OUTL_LEN],
    pub gbal_diff_th_str: u16,
    pub gbal_edge_protect_th: u16,
    pub gbal_str_luma_low_bnd: u16,
    pub gbal_edge_luma_low_bnd: u16,
    pub filter_th_b: [u16; IQ_NR_TH_NUM],
    pub filter_lut_b: [u16; IQ_NR_TH_LUT],
    pub filter_clamp_th: [u16; IQ_NR_FILTER_NUM],
    pub filter_clamp_mul: [u8; IQ_NR_FILTER_NUM],
    pub dbcs_step_y: u32,
    pub dbcs_step_c: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtNrParam {
    pub id: u32,
    pub outl_enable: i32,
    pub gbal_enable: i32,
    pub filter_enable: i32,
    pub dbcs_enable: i32,
    pub dbcs_proc_location: u32,
    pub mode: u32,
    pub manual_param: IqNrTuneParam,
    pub auto_param: [IqNrTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtNrParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqToneAutoParam {
    pub lv: u32,
    pub tone_level: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqGammaAutoParam {
    pub lv: u32,
    pub gamma_level: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IqtGammaParamRaw {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub auto_sel: u32,
    pub manual_separate_enable: i32,
    pub manual_lut: [u32; IQ_GAMMA_LEN],
    pub manual_lut_r: [u32; IQ_GAMMA_LEN],
    pub manual_lut_b: [u32; IQ_GAMMA_LEN],
    pub auto_set0_level: u32,
    pub auto_set0_lut: [u32; IQ_GAMMA_LEN],
    pub auto_set1_level: u32,
    pub auto_set1_lut: [u32; IQ_GAMMA_LEN],
    pub auto_set2_level: u32,
    pub auto_set2_lut: [u32; IQ_GAMMA_LEN],
    pub auto_set3_level: u32,
    pub auto_set3_lut: [u32; IQ_GAMMA_LEN],
    pub auto_set4_level: u32,
    pub auto_set4_lut: [u32; IQ_GAMMA_LEN],
    pub auto_param: [IqGammaAutoParam; IQ_GAMMA_ID_MAX_NUM],
}
impl WireStruct for IqtGammaParamRaw {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqCcmManualParam {
    pub coef: [i16; IQ_CCM_LEN],
    pub hue_tab: [u8; IQ_CCM_HUETAB_LEN],
    pub sat_tab: [i8; IQ_CCM_SATTAB_LEN],
    pub int_tab: [i8; IQ_CCM_INTTAB_LEN],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqCcmAutoParam {
    pub ct: u32,
    pub coef: [i16; IQ_CCM_LEN],
    pub hue_tab: [u8; IQ_CCM_HUETAB_LEN],
    pub sat_tab: [i8; IQ_CCM_SATTAB_LEN],
    pub int_tab: [i8; IQ_CCM_INTTAB_LEN],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtCcmParam {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub manual_param: IqCcmManualParam,
    pub auto_param: [IqCcmAutoParam; IQ_COLOR_ID_MAX_NUM],
}
impl WireStruct for IqtCcmParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqColorTuneParam {
    pub c_con: u8,
    pub fstab: [u8; IQ_COLOR_FSTAB_LEN],
    pub fdtab: [u8; IQ_COLOR_FDTAB_LEN],
    pub cconlut: [u16; IQ_COLOR_CCON_LEN],
    pub vdet_div: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtColorParam {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub manual_param: IqColorTuneParam,
    pub auto_param: [IqColorTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtColorParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqContrastTuneParam {
    pub y_con: u8,
    pub lce_lum_wt_lut: [u8; IQ_CONTRAST_LCE_LEN],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtContrastParam {
    pub id: u32,
    pub enable: i32,
    pub lce_enable: i32,
    pub mode: u32,
    pub lce_subimg_size_h: u32,
    pub lce_subimg_size_v: u32,
    pub manual_param: IqContrastTuneParam,
    pub auto_param: [IqContrastTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtContrastParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqEdgeTuneParam {
    pub energy_w_sel: u32,
    pub th_flat_low: u32,
    pub th_flat_high: u32,
    pub th_edge_low: u32,
    pub th_edge_high: u32,
    pub thin_freq: u32,
    pub robust_freq: u32,
    pub wt_low: u32,
    pub wt_high: u32,
    pub dir_kernel_sel: u32,
    pub dir_low_bound: u16,
    pub dir_eng_blend_w: u8,
    pub blending_low_luma_w: u8,
    pub blending_high_luma_w: u8,
    pub edge_enh_p: u32,
    pub edge_enh_n: u32,
    pub str_flat: u8,
    pub str_edge: u8,
    pub edge_ethr_low: u32,
    pub edge_ethr_high: u32,
    pub edge_etab_low: u32,
    pub edge_etab_high: u32,
    pub es_ethr_low: u32,
    pub es_ethr_high: u32,
    pub es_etab_low: u32,
    pub es_etab_high: u32,
    pub overshoot_str: u32,
    pub undershoot_str: u32,
    pub motion_str: [u8; IQ_EDGE_OBJECT_NUM],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtEdgeParam {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub blending_th: u8,
    pub edge_map_lut: [u8; IQ_EDGE_LUT_LEN],
    pub es_map_lut: [u8; IQ_EDGE_LUT_LEN],
    pub edge_tab: [u8; IQ_EDGE_HUE_NUM],
    pub th_overshoot: u32,
    pub th_undershoot: u32,
    pub reduce_ratio: u32,
    pub manual_param: IqEdgeTuneParam,
    pub auto_param: [IqEdgeTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtEdgeParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Iq3dnrTuneParam {
    pub pf_str: u8,
    pub cost_blend: u8,
    pub sad_penalty: [u16; IQ_3DNR_PENALTY_LEN],
    pub detail_penalty: [u8; IQ_3DNR_PENALTY_LEN],
    pub switch_th: [u8; IQ_3DNR_SWITCH_LEN],
    pub switch_rto: u8,
    pub probability: u8,
    pub sad_base: [u16; IQ_3DNR_BASE_LEN],
    pub sad_coefa: [u8; IQ_3DNR_COEFA_LEN],
    pub sad_coefb: [u16; IQ_3DNR_COEFB_LEN],
    pub sad_std: [u16; IQ_3DNR_STD_LEN],
    pub fth: [u8; IQ_3DNR_TH_NUM],
    pub mv_th: u8,
    pub mix_ratio: [u8; IQ_3DNR_NODE_NUM],
    pub ds_th: u8,
    pub blur_eth: u16,
    pub luma_residue_th: [u8; IQ_3DNR_OBJECT_NUM],
    pub chroma_residue_th: u8,
    pub tf0_blur_str: [u8; IQ_3DNR_OBJECT_NUM],
    pub tf0_blur_estr: u8,
    pub tf0_y_str: [u8; IQ_3DNR_OBJECT_NUM],
    pub tf0_c_str: [u8; IQ_3DNR_OBJECT_NUM],
    pub tf0_u_th: u8,
    pub tf0_v_th: u8,
    pub tf0_uv_ratio: [u8; IQ_3DNR_TF0_OBJECT_NUM],
    pub pre_filter_str: [u8; IQ_3DNR_FREQ_NUM],
    pub pre_filter_rto: [u8; IQ_3DNR_RATIO_NUM],
    pub snr_base_th: u32,
    pub tnr_base_th: u32,
    pub freq_wet: [u8; IQ_3DNR_FREQ_NUM],
    pub luma_wet: [u8; IQ_3DNR_F3_LUT_LEN],
    pub snr_str: [u8; IQ_3DNR_OBJECT_NUM],
    pub tnr_str: [u8; IQ_3DNR_OBJECT_NUM],
    pub luma_3d_lut: [u8; IQ_3DNR_F4_LUT_LEN],
    pub luma_3d_rto: [u8; IQ_3DNR_RATIO_NUM],
    pub chroma_3d_lut: [u8; IQ_3DNR_F4_LUT_LEN],
    pub chroma_3d_rto: [u8; IQ_3DNR_RATIO_NUM],
    pub luma_comp_str: u8,
    pub fcvg_start_point: u8,
    pub fcvg_step_size: u8,
    pub motion_sat_ratio: u8,
    pub cshk_th: [u16; IQ_3DNR_LUMA_LEN],
    pub cshk_val: [u8; IQ_3DNR_LUMA_LEN],
    pub dc_ratio0: u8,
    pub dc_ratio1: u8,
    pub ms_adj_th: [u8; IQ_3DNR_MS_ADJ_TH_NUM],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Iqt3dnrParam {
    pub id: u32,
    pub enable: i32,
    pub fcvg_enable: i32,
    pub ms_adj_enable: i32,
    pub mode: u32,
    pub manual_param: Iq3dnrTuneParam,
    pub auto_param: [Iq3dnrTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for Iqt3dnrParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqWdrManualParam {
    pub strength: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqWdrAutoParam {
    pub level: u32,
    pub strength_min: u32,
    pub strength_max: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IqtWdrParamRaw {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub subimg_size_h: u32,
    pub subimg_size_v: u32,
    pub max_gain: u32,
    pub min_gain: u32,
    pub halo_ratio: u8,
    pub halo_slope: u8,
    pub fbc_ratio: u8,
    pub gain_protect_str: u16,
    pub lut_left: [u16; IQ_WDR_LEFT_NUM],
    pub lut_right: [u16; IQ_WDR_RIGHT_NUM],
    pub manual_param: IqWdrManualParam,
    pub auto_param: [IqWdrAutoParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtWdrParamRaw {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqDefogTuneParam {
    pub outbld_wt: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqtDefogParam {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub manual_param: IqDefogTuneParam,
    pub auto_param: [IqDefogTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtDefogParam {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct IqDneTuneParam {
    pub effect: u8,
    pub motion_value_s: u8,
    pub motion_value_t: u8,
    pub motion_value_m: u8,
    pub ee_str_s: u8,
    pub blend_gain_s: u8,
    pub blend_gain_t: u8,
    pub blend_gain_m: u8,
    pub blend_gain_lut: [u8; IQ_DNE_BLEND_LUT_LEN],
    pub blend_thr_lut: [u16; IQ_DNE_BLEND_LUT_LEN],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IqtDneParamRaw {
    pub id: u32,
    pub enable: i32,
    pub le_enable: i32,
    pub mode: u32,
    pub le_sel: u32,
    pub le_lut_l: [u16; IQ_DNE_LE_LUT_L],
    pub le_lut_r: [u16; IQ_DNE_LE_LUT_R],
    pub reduce_ratio: u32,
    pub manual_param: IqDneTuneParam,
    pub auto_param: [IqDneTuneParam; IQ_GAIN_ID_MAX_NUM],
}
impl WireStruct for IqtDneParamRaw {}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IqtToneParamRaw {
    pub id: u32,
    pub enable: i32,
    pub mode: u32,
    pub auto_sel: u32,
    pub tone_in_yv_blend_lut: [u8; IQ_TONE_INPUT_YV_BLD_NUM],
    pub manual_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub manual_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_set0_level: u32,
    pub auto_set0_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub auto_set0_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_set1_level: u32,
    pub auto_set1_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub auto_set1_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_set2_level: u32,
    pub auto_set2_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub auto_set2_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_set3_level: u32,
    pub auto_set3_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub auto_set3_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_set4_level: u32,
    pub auto_set4_lut_left: [u16; IQ_TONE_LEFT_NUM],
    pub auto_set4_lut_right: [u16; IQ_TONE_RIGHT_NUM],
    pub auto_param: [IqToneAutoParam; IQ_TONE_ID_MAX_NUM],
}
impl WireStruct for IqtToneParamRaw {}

// Compile-time size assertions verified against arm-ca32-linux-uclibcgnueabihf-gcc
const _: () = {
    assert!(size_of::<IsptFunc>() == 88);
    assert!(size_of::<IsptSensorInfo>() == 204);
    assert!(size_of::<IsptUiLevel>() == 8);

    assert!(size_of::<AeStatusInfo>() == 1112);
    assert!(size_of::<AetStatusInfo>() == 1120);
    assert!(size_of::<AetExpectLum>() == 180);
    assert!(size_of::<AetOverExposure>() == 436);
    assert!(size_of::<AetConvergence>() == 48);
    assert!(size_of::<AetManual>() == 32);

    assert!(size_of::<AwbtStatus>() == 44);
    assert!(size_of::<AwbtWbRatio>() == 12);
    assert!(size_of::<AwbtManual>() == 20);
    assert!(size_of::<AwbtTarget>() == 76);
    assert!(size_of::<AwbtConverge>() == 16);

    assert!(size_of::<IqObTuneParam>() == 52);
    assert!(size_of::<IqtObParam>() == 900);
    assert!(size_of::<IqNrTuneParam>() == 104);
    assert!(size_of::<IqtNrParam>() == 1796);
    assert!(size_of::<IqtToneParamRaw>() == 1072);
    assert!(size_of::<IqtGammaParamRaw>() == 4208);
    assert!(size_of::<IqCcmManualParam>() == 90);
    assert!(size_of::<IqCcmAutoParam>() == 96);
    assert!(size_of::<IqtCcmParam>() == 584);
    assert!(size_of::<IqColorTuneParam>() == 70);
    assert!(size_of::<IqtColorParam>() == 1204);
    assert!(size_of::<IqContrastTuneParam>() == 10);
    assert!(size_of::<IqtContrastParam>() == 196);
    assert!(size_of::<IqEdgeTuneParam>() == 104);
    assert!(size_of::<IqtEdgeParam>() == 1852);
    assert!(size_of::<Iq3dnrTuneParam>() == 208);
    assert!(size_of::<Iqt3dnrParam>() == 3556);
    assert!(size_of::<IqtWdrParamRaw>() == 396);
    assert!(size_of::<IqtDefogParam>() == 32);
    assert!(size_of::<IqDneTuneParam>() == 60);
    assert!(size_of::<IqtDneParamRaw>() == 1208);
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn arm32_field_offsets_match_gcc() {
        assert_eq!(offset_of!(AetStatusInfo, status_info), 8);
        assert_eq!(offset_of!(AeStatusInfo, ev), 8);
        assert_eq!(offset_of!(AeStatusInfo, lum), 20);
        assert_eq!(offset_of!(AeStatusInfo, expotime), 28);
        assert_eq!(offset_of!(AeStatusInfo, iso_gain), 36);
        assert_eq!(offset_of!(AeStatusInfo, expect_lum), 44);
        assert_eq!(offset_of!(AeStatusInfo, overexp_cnt), 60);
        assert_eq!(offset_of!(AeStatusInfo, la_data), 68);
        assert_eq!(offset_of!(AeStatusInfo, hist_data), 580);
        assert_eq!(offset_of!(AeStatusInfo, sensor_gain), 1096);
        assert_eq!(offset_of!(AeStatusInfo, dgain), 1104);
        assert_eq!(offset_of!(AetManual, manual), 8);
        assert_eq!(offset_of!(AeManual, totalgain), 16);
        // Inner IQ offsets = IQT offset - 4 (id)
        assert_eq!(offset_of!(IqtEdgeParam, manual_param), 4 + 80);
        assert_eq!(offset_of!(IqtEdgeParam, auto_param), 4 + 184);
        assert_eq!(offset_of!(Iqt3dnrParam, manual_param), 4 + 16);
        assert_eq!(offset_of!(Iqt3dnrParam, auto_param), 4 + 224);
        assert_eq!(offset_of!(IqtDneParamRaw, manual_param), 4 + 184);
        assert_eq!(offset_of!(IqtDneParamRaw, auto_param), 4 + 244);
        assert_eq!(offset_of!(IqtCcmParam, manual_param), 4 + 8);
        assert_eq!(offset_of!(IqtCcmParam, auto_param), 4 + 100);
        assert_eq!(offset_of!(IqtColorParam, manual_param), 4 + 8);
        assert_eq!(offset_of!(IqtColorParam, auto_param), 4 + 78);
        assert_eq!(offset_of!(IqtNrParam, manual_param), 4 + 24);
        assert_eq!(offset_of!(IqtNrParam, auto_param), 4 + 128);
        assert_eq!(offset_of!(IqtObParam, manual_param), 4 + 12);
        assert_eq!(offset_of!(IqtObParam, auto_param), 4 + 64);
    }
}
