use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

use crate::modules::get_struct;
use crate::protocol::*;
use crate::structs::*;

fn join_csv<T: ToString>(vals: &[T]) -> String {
    vals.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

/// 保留原格式与未修改 section 的 Novatek .cfg 更新器
pub struct CfgDoc {
    lines: Vec<String>,
    line_ending: &'static str,
}

impl CfgDoc {
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("读取 cfg 失败: {}", path.display()))?;
        let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };
        let lines = content.lines().map(|l| l.to_string()).collect();
        Ok(Self { lines, line_ending })
    }

    pub fn set(&mut self, section: &str, key: &str, value: String) -> bool {
        let sec_header = format!("[{}]", section);
        let mut in_sec = false;
        let mut sec_end = None;
        for (i, line) in self.lines.iter_mut().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                if in_sec {
                    sec_end = Some(i);
                    break;
                }
                in_sec = trimmed == sec_header;
                continue;
            }
            if in_sec {
                if let Some((k, _)) = trimmed.split_once('=') {
                    if k.trim() == key {
                        let new_line = format!("{}={}", key, value);
                        if *line != new_line {
                            *line = new_line;
                            return true;
                        }
                        return false;
                    }
                }
            }
        }
        if in_sec {
            let insert_at = sec_end.unwrap_or(self.lines.len());
            self.lines.insert(insert_at, format!("{}={}", key, value));
            return true;
        }
        false
    }

    fn set_pairs(&mut self, section: &str, pairs: &[(&str, String)], cnt: &mut usize) {
        for (k, v) in pairs {
            if self.set(section, k, v.clone()) {
                *cnt += 1;
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut out = self.lines.join(self.line_ending);
        out.push_str(self.line_ending);
        std::fs::write(path, out)
            .with_context(|| format!("写入 cfg 失败: {}", path.display()))?;
        Ok(())
    }

    pub fn to_map(&self) -> BTreeMap<(String, String), String> {
        let mut map = BTreeMap::new();
        let mut cur_sec = String::new();
        for line in &self.lines {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
                continue;
            }
            if t.starts_with('[') && t.ends_with(']') {
                cur_sec = t[1..t.len() - 1].to_string();
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                map.insert((cur_sec.clone(), k.trim().to_string()), v.trim().to_string());
            }
        }
        map
    }
}

pub fn export_cfg(client: &mut IspClient, isp_id: u32, base_path: &Path, out_path: &Path) -> Result<Value> {
    let mut doc = CfgDoc::load(base_path)?;
    let mut updated = 0usize;

    // ---------------- AE ----------------
    if let Ok(ae_lum) = get_struct::<AetExpectLum>(client, 'e', AET_ITEM_EXPECT_LUM, AE_IOC_GET_EXPECT_LUM, isp_id) {
        let e = &ae_lum.expect_lum;
        doc.set_pairs("NVT_AE", &[
            ("expect_lum_mov", e.lum_mov.to_string()),
            ("expect_lum_photo", e.lum_photo.to_string()),
            ("expect_ratio_mov", join_csv(&e.tab_ratio_mov)),
            ("expect_ratio_photo", join_csv(&e.tab_ratio_photo)),
        ], &mut updated);
    }
    if let Ok(c) = get_struct::<AetLaClamp>(client, 'e', AET_ITEM_LA_CLAMP, AE_IOC_GET_LA_CLAMP, isp_id) {
        doc.set_pairs("NVT_AE", &[
            ("la_clamp_tab_normal_h", join_csv(&c.tab_normal_h)),
            ("la_clamp_tab_normal_l", join_csv(&c.tab_normal_l)),
            ("la_clamp_tab_shdr_h", join_csv(&c.tab_shdr_h)),
            ("la_clamp_tab_shdr_l", join_csv(&c.tab_shdr_l)),
        ], &mut updated);
    }
    if let Ok(ae_ov) = get_struct::<AetOverExposure>(client, 'e', AET_ITEM_OVER_EXPOSURE, AE_IOC_GET_OVER_EXPOSURE, isp_id) {
        let o = &ae_ov.over_exposure;
        doc.set_pairs("NVT_AE", &[
            ("over_exp_enable", o.enable.to_string()),
            ("over_exp_lum", o.lum.to_string()),
            ("over_exp_speed", o.speed.to_string()),
            ("over_exp_ratio", join_csv(&o.tab_ratio)),
            ("over_exp_thr_mov", join_csv(&o.tab_thr_mov)),
            ("over_exp_thr_photo", join_csv(&o.tab_thr_photo)),
            ("over_exp_maxcnt", join_csv(&o.tab_maxcnt)),
            ("over_exp_mincnt", join_csv(&o.tab_mincnt)),
        ], &mut updated);
    }
    if let Ok(ae_c) = get_struct::<AetConvergence>(client, 'e', AET_ITEM_CONVERGENCE, AE_IOC_GET_CONVERGENCE, isp_id) {
        let c = &ae_c.convergence;
        doc.set_pairs("NVT_AE", &[
            ("conv_skip_frame", c.skip_frame.to_string()),
            ("conv_speed", c.speed.to_string()),
            ("conv_range_conv", format!("{},{}", c.range_conv.h, c.range_conv.l)),
            ("conv_freeze_en", c.freeze_en.to_string()),
            ("conv_freeze_cyc", c.freeze_cyc.to_string()),
            ("conv_freeze_thr", c.freeze_thr.to_string()),
            ("conv_slowshoot_en", c.slowshoot_en.to_string()),
            ("conv_slowshoot_range", c.slowshoot_range.to_string()),
            ("conv_slowshoot_thr", c.slowshoot_thr.to_string()),
            ("conv_stable_counter", c.stable_counter.to_string()),
        ], &mut updated);
    }
    if let Ok(m) = get_struct::<AetCurveGenMovie>(client, 'e', AET_ITEM_CURVE_GEN_MOVIE, AE_IOC_GET_CURVE_GEN_MOVIE, isp_id) {
        doc.set_pairs("NVT_AE", &[
            ("curvegen_movie_iso_calcoef", m.iso_calcoef.to_string()),
            ("curvegen_movie_freq", m.freq.to_string()),
            ("curvegen_movie_node_num", m.node_num.to_string()),
            ("curvegen_movie_iso_max", m.iso_max.to_string()),
            ("curvegen_movie_hdr_ratio", join_csv(&m.hdr_ratio)),
            ("curvegen_movie_auto_lowlight_en", m.auto_lowlight_en.to_string()),
            ("curvegen_movie_iso_mode", m.iso_mode.to_string()),
            ("curvegen_movie_isp_gain_thres", m.isp_gain_thres.to_string()),
            ("curvegen_movie_flicker_mode", m.flicker_mode.to_string()),
        ], &mut updated);
        for (i, n) in m.node.iter().enumerate() {
            if doc.set("NVT_AE", &format!("curvegen_movie_node{}", i), format!("{},{},{},{}", n.expt, n.iso, n.aperture, n.reserved)) {
                updated += 1;
            }
        }
        for (i, e) in m.ext_fps.iter().enumerate() {
            if doc.set("NVT_AE", &format!("curvegen_movie_extend_fps{}", i), format!("{},{}", e.sensor_fps, e.extend_fps)) {
                updated += 1;
            }
        }
    }
    if let Ok(p) = get_struct::<AetCurveGenPhoto>(client, 'e', AET_ITEM_CURVE_GEN_PHOTO, AE_IOC_GET_CURVE_GEN_PHOTO, isp_id) {
        doc.set_pairs("NVT_AE", &[
            ("curvegen_photo_node_num", p.node_num.to_string()),
            ("curvegen_photo_expt_max", p.expt_max.to_string()),
            ("curvegen_photo_iso_max", p.iso_max.to_string()),
            ("curvegen_photo_iso_mode", p.iso_mode.to_string()),
            ("curvegen_photo_isp_gain_thres", p.isp_gain_thres.to_string()),
        ], &mut updated);
        for (i, n) in p.node.iter().enumerate() {
            if doc.set("NVT_AE", &format!("curvegen_photo_node{}", i), format!("{},{},{},{}", n.expt, n.iso, n.aperture, n.reserved)) {
                updated += 1;
            }
        }
    }
    if let Ok(mw) = get_struct::<AetMeterWindow>(client, 'e', AET_ITEM_METER_WIN, AE_IOC_GET_METER_WIN, isp_id) {
        for r in 0..8 {
            if doc.set("NVT_AE", &format!("win_weight{}", r), join_csv(&mw.matrix[r * 8..(r + 1) * 8])) {
                updated += 1;
            }
        }
    }
    if let Ok(lg) = get_struct::<AetLumGamma>(client, 'e', AET_ITEM_LUM_GAMMA, AE_IOC_GET_LUM_GAMMA, isp_id) {
        if doc.set("NVT_AE", "lum_gamma", join_csv(&lg.gamma)) { updated += 1; }
    }
    if let Ok(s) = get_struct::<AetShdr>(client, 'e', AET_ITEM_SHDR, AE_IOC_GET_SHDR, isp_id) {
        doc.set_pairs("NVT_AE", &[
            ("shdr_expy_le", s.expy_le.to_string()),
            ("shdr_tab_ratio_le", join_csv(&s.tab_ratio_le)),
            ("shdr_adj_ratio", join_csv(&s.adj_ratio)),
            ("shdr_mode_sel", s.mode_sel.to_string()),
        ], &mut updated);
    }

    // ---------------- AWB ----------------
    if let Ok(t) = get_struct::<AwbtTh>(client, 'w', AWBT_ITEM_TH, AWB_IOC_GET_TH, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("th_y", format!("{},{}", t.y_l, t.y_u)),
            ("th_rpb", format!("{},{}", t.rpb_l, t.rpb_u)),
            ("th_rsb", format!("{},{}", t.rsb_l, t.rsb_u)),
            ("th_r2g", format!("{},{}", t.r2g_l, t.r2g_u)),
            ("th_b2g", format!("{},{}", t.b2g_l, t.b2g_u)),
            ("th_rmb", format!("{},{}", t.rmb_l, t.rmb_u)),
        ], &mut updated);
    }
    if let Ok(l) = get_struct::<AwbtLv>(client, 'w', AWBT_ITEM_LV, AWB_IOC_GET_LV, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("lv_night", format!("{},{}", l.night_l, l.night_h)),
            ("lv_in", format!("{},{}", l.in_l, l.in_h)),
            ("lv_out", format!("{},{}", l.out_l, l.out_h)),
        ], &mut updated);
    }
    if let Ok(cw) = get_struct::<AwbtCtWeight>(client, 'w', AWBT_ITEM_CT_WEIGHT, AWB_IOC_GET_CT_WEIGHT, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("ct_weight_ctmp", join_csv(&cw.ctmp)),
            ("ct_weight_cx", join_csv(&cw.cx)),
            ("ct_weight_out", join_csv(&cw.out_weight)),
            ("ct_weight_in", join_csv(&cw.in_weight)),
            ("ct_weight_night", join_csv(&cw.night_weight)),
        ], &mut updated);
    }
    if let Ok(awb_t) = get_struct::<AwbtTarget>(client, 'w', AWBT_ITEM_TARGET, AWB_IOC_GET_TARGET, isp_id) {
        let t = &awb_t.target;
        doc.set_pairs("NVT_AWB", &[
            ("target_cx", join_csv(&t.cx)),
            ("target_rg_ratio", join_csv(&t.rg_ratio)),
            ("target_bg_ratio", join_csv(&t.bg_ratio)),
        ], &mut updated);
    }
    if let Ok(ci) = get_struct::<AwbtCtInfo>(client, 'w', AWBT_ITEM_CT_INFO, AWB_IOC_GET_CT_INFO, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("ct_info_temperature", join_csv(&ci.temperature)),
            ("ct_info_r_gain", join_csv(&ci.r_gain)),
            ("ct_info_g_gain", join_csv(&ci.g_gain)),
            ("ct_info_b_gain", join_csv(&ci.b_gain)),
        ], &mut updated);
    }
    if let Ok(mg) = get_struct::<AwbtMwbGain>(client, 'w', AWBT_ITEM_MWB_GAIN, AWB_IOC_GET_MWB_GAIN, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("mwb_r_gain", join_csv(&mg.r_gain)),
            ("mwb_g_gain", join_csv(&mg.g_gain)),
            ("mwb_b_gain", join_csv(&mg.b_gain)),
        ], &mut updated);
    }
    if let Ok(awb_c) = get_struct::<AwbtConverge>(client, 'w', AWBT_ITEM_CONVERGE, AWB_IOC_GET_CONVERGE, isp_id) {
        let c = &awb_c.converge;
        doc.set_pairs("NVT_AWB", &[
            ("conv_skip_frame", c.skip_frame.to_string()),
            ("conv_speed", c.speed.to_string()),
            ("conv_tolerance", c.tolerance.to_string()),
        ], &mut updated);
    }
    if let Ok(eb) = get_struct::<AwbtExpandBlock>(client, 'w', AWBT_ITEM_EXPAND_BLOCK, AWB_IOC_GET_EXPAND_BLOCK, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("expand_block_mode", join_csv(&eb.mode)),
            ("expand_block_lv_l", join_csv(&eb.lv_l)),
            ("expand_block_lv_h", join_csv(&eb.lv_h)),
            ("expand_block_y_l", join_csv(&eb.y_l)),
            ("expand_block_y_u", join_csv(&eb.y_u)),
            ("expand_block_rpb_l", join_csv(&eb.rpb_l)),
            ("expand_block_rpb_u", join_csv(&eb.rpb_u)),
            ("expand_block_rsb_l", join_csv(&eb.rsb_l)),
            ("expand_block_rsb_u", join_csv(&eb.rsb_u)),
        ], &mut updated);
    }
    if let Ok(lw) = get_struct::<AwbtLumaWeight>(client, 'w', AWBT_ITEM_LUMA_WEIGHT, AWB_IOC_GET_LUMA_WEIGHT, isp_id) {
        doc.set_pairs("NVT_AWB", &[
            ("luma_weight_enable", lw.en.to_string()),
            ("luma_weight_y", join_csv(&lw.y)),
            ("luma_weight_w", join_csv(&lw.w)),
        ], &mut updated);
    }

    // ---------------- AF (可选驱动) ----------------
    if let Ok(v) = get_struct::<AftAlgMethod>(client, 'f', AFT_ITEM_ALG_METHOD, AF_IOC_GET_ALG_METHOD, isp_id) {
        if doc.set("NVT_AF", "alg_method", v.alg_method.to_string()) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftShotMode>(client, 'f', AFT_ITEM_SHOT_MODE, AF_IOC_GET_SHOT_MODE, isp_id) {
        if doc.set("NVT_AF", "shot_mode", v.shot_mode.to_string()) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftSearchDir>(client, 'f', AFT_ITEM_SEARCH_DIR, AF_IOC_GET_SEARCH_DIR, isp_id) {
        if doc.set("NVT_AF", "search_dir", v.search_dir.to_string()) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftSkipFrame>(client, 'f', AFT_ITEM_SKIP_FRAME, AF_IOC_GET_SKIP_FRAME, isp_id) {
        if doc.set("NVT_AF", "skip_frame", v.skip_frame.to_string()) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftThres>(client, 'f', AFT_ITEM_THRES, AF_IOC_GET_THRES, isp_id) {
        if doc.set("NVT_AF", "thres", format!("{},{},{},{}", v.thres_rough, v.thres_fine, v.thres_final, v.thres_restart)) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftStepSize>(client, 'f', AFT_ITEM_STEP_SIZE, AF_IOC_GET_STEP_SIZE, isp_id) {
        if doc.set("NVT_AF", "step_size", format!("{},{},{}", v.step_rough, v.step_fine, v.step_final)) { updated += 1; }
    }
    if let Ok(v) = get_struct::<AftMaxCount>(client, 'f', AFT_ITEM_MAX_COUNT, AF_IOC_GET_MAX_COUNT, isp_id) {
        if doc.set("NVT_AF", "max_search_cnt", v.max_count.to_string()) { updated += 1; }
    }

    // ---------------- IQ ----------------
    if let Ok(ob) = get_struct::<IqtObParam>(client, 'q', IQT_ITEM_OB_PARAM, IQ_IOC_GET_OB, isp_id) {
        doc.set_pairs("OB", &[
            ("enable", ob.enable.to_string()),
            ("avg_enable", ob.avg_enable.to_string()),
            ("mode", ob.mode.to_string()),
        ], &mut updated);
        let write_ob = |doc: &mut CfgDoc, sec: &str, p: &IqObTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("cofs", join_csv(&p.cofs)),
                ("cofs_1", join_csv(&p.cofs_1)),
                ("cofs_2", join_csv(&p.cofs_2)),
                ("avg_gain", p.avg_gain.to_string()),
            ], cnt);
        };
        write_ob(&mut doc, "OB_M", &ob.manual_param, &mut updated);
        for (i, p) in ob.auto_param.iter().enumerate() { write_ob(&mut doc, &format!("OB_{}", i), p, &mut updated); }
    }
    if let Ok(nr) = get_struct::<IqtNrParam>(client, 'q', IQT_ITEM_NR_PARAM, IQ_IOC_GET_NR, isp_id) {
        doc.set_pairs("NR", &[
            ("outl_enable", nr.outl_enable.to_string()),
            ("gbal_enable", nr.gbal_enable.to_string()),
            ("filter_enable", nr.filter_enable.to_string()),
            ("dbcs_enable", nr.dbcs_enable.to_string()),
            ("dbcs_proc_location", nr.dbcs_proc_location.to_string()),
            ("mode", nr.mode.to_string()),
        ], &mut updated);
        let write_nr = |doc: &mut CfgDoc, sec: &str, p: &IqNrTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("outl_ord_protect_th", p.outl_ord_protect_th.to_string()),
                ("outl_ord_blend_w", p.outl_ord_blend_w.to_string()),
                ("outl_avg_mode", p.outl_avg_mode.to_string()),
                ("outl_sel", p.outl_sel.to_string()),
                ("outl_bright_th", join_csv(&p.outl_bright_th)),
                ("outl_dark_th", join_csv(&p.outl_dark_th)),
                ("gbal_diff_th_str", p.gbal_diff_th_str.to_string()),
                ("gbal_edge_protect_th", p.gbal_edge_protect_th.to_string()),
                ("gbal_str_luma_low_bnd", p.gbal_str_luma_low_bnd.to_string()),
                ("gbal_edge_luma_low_bnd", p.gbal_edge_luma_low_bnd.to_string()),
                ("filter_th_b", join_csv(&p.filter_th_b)),
                ("filter_lut_b", join_csv(&p.filter_lut_b)),
                ("filter_clamp_th", join_csv(&p.filter_clamp_th)),
                ("filter_clamp_mul", join_csv(&p.filter_clamp_mul)),
                ("dbcs_step_y", p.dbcs_step_y.to_string()),
                ("dbcs_step_c", p.dbcs_step_c.to_string()),
            ], cnt);
        };
        write_nr(&mut doc, "NR_M", &nr.manual_param, &mut updated);
        for (i, p) in nr.auto_param.iter().enumerate() { write_nr(&mut doc, &format!("NR_{}", i), p, &mut updated); }
    }
    if let Ok(cfa) = get_struct::<IqtCfaParam>(client, 'q', IQT_ITEM_CFA_PARAM, IQ_IOC_GET_CFA, isp_id) {
        if doc.set("CFA", "mode", cfa.mode.to_string()) { updated += 1; }
        let write_cfa = |doc: &mut CfgDoc, sec: &str, p: &IqCfaTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("edge_dth", p.edge_dth.to_string()),
                ("edge_dth2", p.edge_dth2.to_string()),
                ("freq_th", p.freq_th.to_string()),
                ("fcs_weight", p.fcs_weight.to_string()),
                ("fcs_strength", join_csv(&p.fcs_strength)),
            ], cnt);
        };
        write_cfa(&mut doc, "CFA_M", &cfa.manual_param, &mut updated);
        for (i, p) in cfa.auto_param.iter().enumerate() { write_cfa(&mut doc, &format!("CFA_{}", i), p, &mut updated); }
    }
    if let Ok(lca) = get_struct::<IqtLcaParam>(client, 'q', IQT_ITEM_LCA_PARAM, IQ_IOC_GET_LCA, isp_id) {
        doc.set_pairs("LCA", &[
            ("enable", lca.enable.to_string()),
            ("y_restore_en", lca.y_restore_en.to_string()),
            ("y_dith_en", lca.y_dith_en.to_string()),
            ("mode", lca.mode.to_string()),
        ], &mut updated);
        let write_lca = |doc: &mut CfgDoc, sec: &str, p: &IqLcaTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("si_edge_th", join_csv(&p.si_edge_th)),
                ("mi_edge_pre_filter_src_w", p.mi_edge_pre_filter_src_w.to_string()),
                ("mi_edge_th_l", join_csv(&p.mi_edge_th_l)),
                ("mi_edge_th_h", join_csv(&p.mi_edge_th_h)),
                ("y_lpf_strength", p.y_lpf_strength.to_string()),
                ("y_diff_gain_l", join_csv(&p.y_diff_gain_l)),
                ("y_diff_gain_m", join_csv(&p.y_diff_gain_m)),
                ("y_still_ker_size_sel", p.y_still_ker_size_sel.to_string()),
                ("y_motion_ker_size_sel", p.y_motion_ker_size_sel.to_string()),
                ("y_center_ref_w", join_csv(&p.y_center_ref_w)),
                ("y_filter_level", join_csv(&p.y_filter_level)),
                ("y_coring_still_clamp", join_csv(&p.y_coring_still_clamp)),
                ("y_coring_motion_clamp", join_csv(&p.y_coring_motion_clamp)),
                ("y_coring_still_gain", join_csv(&p.y_coring_still_gain)),
                ("y_coring_motion_gain", join_csv(&p.y_coring_motion_gain)),
                ("y_coring_still_cutoff", join_csv(&p.y_coring_still_cutoff)),
                ("y_coring_motion_cutoff", join_csv(&p.y_coring_motion_cutoff)),
                ("y_restore_l_based_step", p.y_restore_l_based_step.to_string()),
                ("y_restore_l_based_c_th", join_csv(&p.y_restore_l_based_c_th)),
                ("y_restore_l_based_still_w", join_csv(&p.y_restore_l_based_still_w)),
                ("y_restore_l_based_motion_w", join_csv(&p.y_restore_l_based_motion_w)),
                ("y_restore_c_based_step", p.y_restore_c_based_step.to_string()),
                ("y_restore_c_based_still_w", join_csv(&p.y_restore_c_based_still_w)),
                ("y_restore_c_based_motion_w", join_csv(&p.y_restore_c_based_motion_w)),
                ("y_restore_e_based_still_w", join_csv(&p.y_restore_e_based_still_w)),
                ("y_restore_e_based_motion_w", join_csv(&p.y_restore_e_based_motion_w)),
                ("y_out_wt", p.y_out_wt.to_string()),
                ("c_still_ker_size_sel", p.c_still_ker_size_sel.to_string()),
                ("c_motion_ker_size_sel", p.c_motion_ker_size_sel.to_string()),
                ("c_center_ref_w", join_csv(&p.c_center_ref_w)),
                ("c_filter_level", join_csv(&p.c_filter_level)),
                ("c_coring_still_clamp", join_csv(&p.c_coring_still_clamp)),
                ("c_coring_motion_clamp", join_csv(&p.c_coring_motion_clamp)),
                ("c_coring_still_gain", join_csv(&p.c_coring_still_gain)),
                ("c_coring_motion_gain", join_csv(&p.c_coring_motion_gain)),
                ("c_coring_still_cutoff", join_csv(&p.c_coring_still_cutoff)),
                ("c_coring_motion_cutoff", join_csv(&p.c_coring_motion_cutoff)),
                ("c_out_wt", p.c_out_wt.to_string()),
                ("y_dith_still_smooth", join_csv(&p.y_dith_still_smooth)),
                ("y_dith_still_trans", join_csv(&p.y_dith_still_trans)),
                ("y_dith_still_edge", join_csv(&p.y_dith_still_edge)),
                ("y_dith_motion_smooth", join_csv(&p.y_dith_motion_smooth)),
                ("y_dith_motion_trans", join_csv(&p.y_dith_motion_trans)),
                ("y_dith_motion_edge", join_csv(&p.y_dith_motion_edge)),
            ], cnt);
        };
        write_lca(&mut doc, "LCA_M", &lca.manual_param, &mut updated);
        for (i, p) in lca.auto_param.iter().enumerate() { write_lca(&mut doc, &format!("LCA_{}", i), p, &mut updated); }
    }
    if let Ok(c) = get_struct::<IqtColorParam>(client, 'q', IQT_ITEM_COLOR_PARAM, IQ_IOC_GET_COLOR, isp_id) {
        doc.set_pairs("COLOR", &[("enable", c.enable.to_string()), ("mode", c.mode.to_string())], &mut updated);
        let write_c = |doc: &mut CfgDoc, sec: &str, p: &IqColorTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("c_con", p.c_con.to_string()),
                ("fstab", join_csv(&p.fstab)),
                ("fdtab", join_csv(&p.fdtab)),
                ("cconlut", join_csv(&p.cconlut)),
                ("vdet_div", p.vdet_div.to_string()),
            ], cnt);
        };
        write_c(&mut doc, "COLOR_M", &c.manual_param, &mut updated);
        for (i, p) in c.auto_param.iter().enumerate() { write_c(&mut doc, &format!("COLOR_{}", i), p, &mut updated); }
    }
    if let Ok(c) = get_struct::<IqtContrastParam>(client, 'q', IQT_ITEM_CONTRAST_PARAM, IQ_IOC_GET_CONTRAST, isp_id) {
        doc.set_pairs("CONTRAST", &[
            ("enable", c.enable.to_string()),
            ("lce_enable", c.lce_enable.to_string()),
            ("mode", c.mode.to_string()),
            ("lce_subimg_size_h", c.lce_subimg_size_h.to_string()),
            ("lce_subimg_size_v", c.lce_subimg_size_v.to_string()),
        ], &mut updated);
        let write_ct = |doc: &mut CfgDoc, sec: &str, p: &IqContrastTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("y_con", p.y_con.to_string()),
                ("lce_lum_wt_lut", join_csv(&p.lce_lum_wt_lut)),
            ], cnt);
        };
        write_ct(&mut doc, "CONTRAST_M", &c.manual_param, &mut updated);
        for (i, p) in c.auto_param.iter().enumerate() { write_ct(&mut doc, &format!("CONTRAST_{}", i), p, &mut updated); }
    }
    if let Ok(e) = get_struct::<IqtEdgeParam>(client, 'q', IQT_ITEM_EDGE_PARAM, IQ_IOC_GET_EDGE, isp_id) {
        doc.set_pairs("EDGE", &[
            ("enable", e.enable.to_string()),
            ("mode", e.mode.to_string()),
            ("blending_th", e.blending_th.to_string()),
            ("edge_map_lut", join_csv(&e.edge_map_lut)),
            ("es_map_lut", join_csv(&e.es_map_lut)),
            ("edge_tab", join_csv(&e.edge_tab)),
            ("th_overshoot", e.th_overshoot.to_string()),
            ("th_undershoot", e.th_undershoot.to_string()),
            ("reduce_ratio", e.reduce_ratio.to_string()),
        ], &mut updated);
        let write_e = |doc: &mut CfgDoc, sec: &str, p: &IqEdgeTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("energy_w_sel", p.energy_w_sel.to_string()),
                ("th_flat_low", p.th_flat_low.to_string()),
                ("th_flat_high", p.th_flat_high.to_string()),
                ("th_edge_low", p.th_edge_low.to_string()),
                ("th_edge_high", p.th_edge_high.to_string()),
                ("thin_freq", p.thin_freq.to_string()),
                ("robust_freq", p.robust_freq.to_string()),
                ("wt", format!("{},{}", p.wt_low, p.wt_high)),
                ("dir_kernel_sel", p.dir_kernel_sel.to_string()),
                ("dir_low_bound", p.dir_low_bound.to_string()),
                ("dir_eng_blend_w", p.dir_eng_blend_w.to_string()),
                ("blending_low_luma_w", p.blending_low_luma_w.to_string()),
                ("blending_high_luma_w", p.blending_high_luma_w.to_string()),
                ("edge_enh", format!("{},{}", p.edge_enh_p, p.edge_enh_n)),
                ("str_flat", p.str_flat.to_string()),
                ("str_edge", p.str_edge.to_string()),
                ("edge_map_th", format!("{},{},{},{}", p.edge_ethr_low, p.edge_ethr_high, p.edge_etab_low, p.edge_etab_high)),
                ("es_map_th", format!("{},{},{},{}", p.es_ethr_low, p.es_ethr_high, p.es_etab_low, p.es_etab_high)),
                ("overshoot_str", p.overshoot_str.to_string()),
                ("undershoot_str", p.undershoot_str.to_string()),
                ("motion_str", join_csv(&p.motion_str)),
            ], cnt);
        };
        write_e(&mut doc, "EDGE_M", &e.manual_param, &mut updated);
        for (i, p) in e.auto_param.iter().enumerate() { write_e(&mut doc, &format!("EDGE_{}", i), p, &mut updated); }
    }
    if let Ok(c) = get_struct::<IqtCcmParam>(client, 'q', IQT_ITEM_CCM_PARAM, IQ_IOC_GET_CCM, isp_id) {
        doc.set_pairs("CCM", &[("enable", c.enable.to_string()), ("mode", c.mode.to_string())], &mut updated);
        doc.set_pairs("CCM_M", &[
            ("coef", join_csv(&c.manual_param.coef)),
            ("hue_tab", join_csv(&c.manual_param.hue_tab)),
            ("sat_tab", join_csv(&c.manual_param.sat_tab)),
            ("int_tab", join_csv(&c.manual_param.int_tab)),
        ], &mut updated);
        for (i, p) in c.auto_param.iter().enumerate() {
            doc.set_pairs(&format!("CCM_{}", i), &[
                ("ct", p.ct.to_string()),
                ("coef", join_csv(&p.coef)),
                ("hue_tab", join_csv(&p.hue_tab)),
                ("sat_tab", join_csv(&p.sat_tab)),
                ("int_tab", join_csv(&p.int_tab)),
            ], &mut updated);
        }
    }
    if let Ok(g) = get_struct::<IqtGammaParamRaw>(client, 'q', IQT_ITEM_GAMMA_PARAM, IQ_IOC_GET_GAMMA, isp_id) {
        doc.set_pairs("GAMMA", &[
            ("enable", g.enable.to_string()),
            ("mode", g.mode.to_string()),
            ("auto_sel", g.auto_sel.to_string()),
            ("manual_separate_enable", g.manual_separate_enable.to_string()),
            ("manual_lut", join_csv(&g.manual_lut)),
            ("manual_lut_r", join_csv(&g.manual_lut_r)),
            ("manual_lut_b", join_csv(&g.manual_lut_b)),
        ], &mut updated);
        for (i, lv, lut) in [
            (0, g.auto_set0_level, &g.auto_set0_lut),
            (1, g.auto_set1_level, &g.auto_set1_lut),
            (2, g.auto_set2_level, &g.auto_set2_lut),
            (3, g.auto_set3_level, &g.auto_set3_lut),
            (4, g.auto_set4_level, &g.auto_set4_lut),
        ] {
            doc.set_pairs("GAMMA", &[
                (&format!("auto_set{}_level", i), lv.to_string()),
                (&format!("auto_set{}_lut", i), join_csv(lut)),
            ], &mut updated);
            doc.set_pairs(&format!("GAMMA_{}", i), &[
                ("lv", g.auto_param[i].lv.to_string()),
                ("gamma_level", g.auto_param[i].gamma_level.to_string()),
            ], &mut updated);
        }
    }
    if let Ok(t) = get_struct::<IqtToneParamRaw>(client, 'q', IQT_ITEM_TONE_PARAM, IQ_IOC_GET_TONE, isp_id) {
        doc.set_pairs("TONE", &[
            ("enable", t.enable.to_string()),
            ("mode", t.mode.to_string()),
            ("auto_sel", t.auto_sel.to_string()),
            ("tone_in_yv_blend_lut", join_csv(&t.tone_in_yv_blend_lut)),
            ("manual_lut_left", join_csv(&t.manual_lut_left)),
            ("manual_lut_right", join_csv(&t.manual_lut_right)),
        ], &mut updated);
        for (i, ap) in t.auto_param.iter().enumerate() {
            doc.set_pairs(&format!("TONE_{}", i), &[
                ("lv", ap.lv.to_string()),
                ("tone_level", ap.tone_level.to_string()),
            ], &mut updated);
        }
    }
    if let Ok(pfr) = get_struct::<IqtPfrParam>(client, 'q', IQT_ITEM_PFR_PARAM, IQ_IOC_GET_PFR, isp_id) {
        doc.set_pairs("PFR", &[
            ("enable", pfr.enable.to_string()),
            ("mode", pfr.mode.to_string()),
            ("luma_lut", join_csv(&pfr.luma_lut)),
            ("set0_en", pfr.set0_en.to_string()),
            ("set0_color_u", pfr.set0_color_u.to_string()),
            ("set0_color_v", pfr.set0_color_v.to_string()),
            ("set1_en", pfr.set1_en.to_string()),
            ("set1_color_u", pfr.set1_color_u.to_string()),
            ("set1_color_v", pfr.set1_color_v.to_string()),
            ("set2_en", pfr.set2_en.to_string()),
            ("set2_color_u", pfr.set2_color_u.to_string()),
            ("set2_color_v", pfr.set2_color_v.to_string()),
            ("set3_en", pfr.set3_en.to_string()),
            ("set3_color_u", pfr.set3_color_u.to_string()),
            ("set3_color_v", pfr.set3_color_v.to_string()),
        ], &mut updated);
        doc.set_pairs("PFR_M", &[
            ("pfr_strength", pfr.manual_param.pfr_strength.to_string()),
            ("luma_th", pfr.manual_param.luma_th.to_string()),
        ], &mut updated);
        for (i, p) in pfr.auto_param.iter().enumerate() {
            doc.set_pairs(&format!("PFR_{}", i), &[
                ("pfr_strength", p.pfr_strength.to_string()),
                ("luma_th", p.luma_th.to_string()),
            ], &mut updated);
        }
    }
    if let Ok(w) = get_struct::<IqtWdrParamRaw>(client, 'q', IQT_ITEM_WDR_PARAM, IQ_IOC_GET_WDR, isp_id) {
        doc.set_pairs("WDR", &[
            ("enable", w.enable.to_string()),
            ("mode", w.mode.to_string()),
            ("max_gain", w.max_gain.to_string()),
            ("min_gain", w.min_gain.to_string()),
            ("halo_ratio", w.halo_ratio.to_string()),
            ("halo_slope", w.halo_slope.to_string()),
            ("fbc_ratio", w.fbc_ratio.to_string()),
            ("gain_protect_str", w.gain_protect_str.to_string()),
            ("lut_left", join_csv(&w.lut_left)),
            ("lut_right", join_csv(&w.lut_right)),
        ], &mut updated);
        if doc.set("WDR_M", "strength", w.manual_param.strength.to_string()) { updated += 1; }
        for (i, p) in w.auto_param.iter().enumerate() {
            doc.set_pairs(&format!("WDR_{}", i), &[
                ("level", p.level.to_string()),
                ("strength_min", p.strength_min.to_string()),
                ("strength_max", p.strength_max.to_string()),
            ], &mut updated);
        }
    }
    if let Ok(we) = get_struct::<IqtWdrEnhParam>(client, 'q', IQT_ITEM_WDR_ENH_PARAM, IQ_IOC_GET_WDR_ENH, isp_id) {
        doc.set_pairs("WDR_ENH", &[
            ("enable", we.enable.to_string()),
            ("enh_ratio", join_csv(&we.enh_ratio)),
        ], &mut updated);
    }
    if let Ok(d) = get_struct::<IqtDefogParam>(client, 'q', IQT_ITEM_DEFOG_PARAM, IQ_IOC_GET_DEFOG, isp_id) {
        doc.set_pairs("DEFOG", &[("enable", d.enable.to_string()), ("mode", d.mode.to_string())], &mut updated);
        if doc.set("DEFOG_M", "outbld_wt", d.manual_param.outbld_wt.to_string()) { updated += 1; }
        for (i, p) in d.auto_param.iter().enumerate() {
            if doc.set(&format!("DEFOG_{}", i), "outbld_wt", p.outbld_wt.to_string()) { updated += 1; }
        }
    }
    if let Ok(s) = get_struct::<IqtShdrParam>(client, 'q', IQT_ITEM_SHDR_PARAM, IQ_IOC_GET_SHDR, isp_id) {
        doc.set_pairs("SHDR", &[
            ("nrs_enable", s.nrs_enable.to_string()),
            ("auto_ev_enable", s.auto_ev_enable.to_string()),
            ("mode", s.mode.to_string()),
            ("fusion_nor_sel", s.fusion_nor_sel.to_string()),
            ("fusion_l_nor_knee", s.fusion_l_nor_knee.to_string()),
            ("fusion_l_nor_range", s.fusion_l_nor_range.to_string()),
            ("fusion_s_nor_knee", s.fusion_s_nor_knee.to_string()),
            ("fusion_s_nor_range", s.fusion_s_nor_range.to_string()),
            ("fusion_dif_sel", s.fusion_dif_sel.to_string()),
            ("fusion_l_dif_knee", s.fusion_l_dif_knee.to_string()),
            ("fusion_l_dif_range", s.fusion_l_dif_range.to_string()),
            ("fusion_s_dif_knee", s.fusion_s_dif_knee.to_string()),
            ("fusion_s_dif_range", s.fusion_s_dif_range.to_string()),
            ("fusion_lum_th", s.fusion_lum_th.to_string()),
            ("fusion_diff_w", join_csv(&s.fusion_diff_w)),
            ("fcurve_y_mean_sel", s.fcurve_y_mean_sel.to_string()),
            ("fcurve_yv_w", s.fcurve_yv_w.to_string()),
            ("fcurve_y_w_lut", join_csv(&s.fcurve_y_w_lut)),
            ("fcurve_left_lut", join_csv(&s.fcurve_left_lut)),
            ("fcurve_right_lut", join_csv(&s.fcurve_right_lut)),
            ("fcurve_end_lut", join_csv(&s.fcurve_end_lut)),
        ], &mut updated);
        let write_shdr = |doc: &mut CfgDoc, sec: &str, p: &IqShdrTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("nrs_diff_th", p.nrs_diff_th.to_string()),
                ("nrs_center_weight", p.nrs_center_weight.to_string()),
                ("nrs_s_str", join_csv(&p.nrs_s_str)),
                ("nrs_clamp_dlt", p.nrs_clamp_dlt.to_string()),
                ("nrs_clamp_mul", p.nrs_clamp_mul.to_string()),
            ], cnt);
        };
        write_shdr(&mut doc, "SHDR_M", &s.manual_param, &mut updated);
        for (i, p) in s.auto_param.iter().enumerate() { write_shdr(&mut doc, &format!("SHDR_{}", i), p, &mut updated); }
    }
    if let Ok(ps) = get_struct::<IqtPostSharpen2Param>(client, 'q', IQT_ITEM_POST_SHARPEN_2_PARAM, IQ_IOC_GET_POST_SHARPEN_2, isp_id) {
        doc.set_pairs("POST_SHARPEN_2", &[("enable", ps.enable.to_string()), ("mode", ps.mode.to_string())], &mut updated);
        let write_ps = |doc: &mut CfgDoc, sec: &str, p: &IqPostSharpen2TuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("noise_level", p.noise_level.to_string()),
                ("noise_curve", join_csv(&p.noise_curve)),
                ("edge_weight_th", p.edge_weight_th.to_string()),
                ("edge_weight_gain", p.edge_weight_gain.to_string()),
                ("th_flat", p.th_flat.to_string()),
                ("th_edge", p.th_edge.to_string()),
                ("flat_region_str", p.flat_region_str.to_string()),
                ("edge_region_str", p.edge_region_str.to_string()),
                ("motion_edge_w_str", p.motion_edge_w_str.to_string()),
                ("tarnsition_edge_w_str", p.tarnsition_edge_w_str.to_string()),
                ("static_edge_w_str", p.static_edge_w_str.to_string()),
                ("coring_th", p.coring_th.to_string()),
                ("blend_inv_gamma", p.blend_inv_gamma.to_string()),
                ("sharp_str", p.sharp_str.to_string()),
                ("bright_halo_clip", p.bright_halo_clip.to_string()),
                ("dark_halo_clip", p.dark_halo_clip.to_string()),
            ], cnt);
        };
        write_ps(&mut doc, "POST_SHARPEN_2_M", &ps.manual_param, &mut updated);
        for (i, p) in ps.auto_param.iter().enumerate() { write_ps(&mut doc, &format!("POST_SHARPEN_2_{}", i), p, &mut updated); }
    }
    if let Ok(yc) = get_struct::<IqtYcurveParam>(client, 'q', IQT_ITEM_YCURVE_PARAM, IQ_IOC_GET_YCURVE, isp_id) {
        doc.set_pairs("YCURVE", &[
            ("enable", yc.enable.to_string()),
            ("ycurve_lut", join_csv(&yc.ycurve_lut)),
        ], &mut updated);
    }
    if let Ok(cst) = get_struct::<IqtCstParam>(client, 'q', IQT_ITEM_CST_PARAM, IQ_IOC_GET_CST, isp_id) {
        doc.set_pairs("CST", &[
            ("mode", cst.mode.to_string()),
            ("cst_coef", join_csv(&cst.cst_coef)),
            ("y_ofs", cst.y_ofs.to_string()),
            ("cb_ofs", cst.cb_ofs.to_string()),
            ("cr_ofs", cst.cr_ofs.to_string()),
        ], &mut updated);
        if doc.set("CST_M", "cstp_ratio", cst.manual_param.cstp_ratio.to_string()) { updated += 1; }
        for (i, p) in cst.auto_param.iter().enumerate() {
            if doc.set(&format!("CST_{}", i), "cstp_ratio", p.cstp_ratio.to_string()) { updated += 1; }
        }
    }
    if let Ok(bnr) = get_struct::<IqtBnrParam>(client, 'q', IQT_ITEM_BNR_PARAM, IQ_IOC_GET_BNR_PARAM, isp_id) {
        doc.set_pairs("BNR", &[
            ("enable", bnr.enable.to_string()),
            ("mo_adj_enable", bnr.mo_adj_enable.to_string()),
            ("mode", bnr.mode.to_string()),
            ("reduce_ratio", bnr.reduce_ratio.to_string()),
        ], &mut updated);
        let write_bnr = |doc: &mut CfgDoc, sec: &str, p: &IqBnrTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("prefilter_str", p.prefilter_str.to_string()),
                ("coef_a", p.coef_a.to_string()),
                ("coef_b", p.coef_b.to_string()),
                ("downsample_th1", p.downsample_th1.to_string()),
                ("downsample_th2", p.downsample_th2.to_string()),
                ("static_region", p.static_region.to_string()),
                ("transision_region", p.transision_region.to_string()),
                ("motion_region", p.motion_region.to_string()),
                ("residue_th", p.residue_th.to_string()),
                ("md_th_l", join_csv(&p.md_th_l)),
                ("md_th_r", join_csv(&p.md_th_r)),
                ("md_base", p.md_base.to_string()),
                ("md_k1", p.md_k1.to_string()),
                ("md_k2", p.md_k2.to_string()),
                ("mo_adj_th", join_csv(&p.mo_adj_th)),
            ], cnt);
        };
        write_bnr(&mut doc, "BNR_M", &bnr.manual_param, &mut updated);
        for (i, p) in bnr.auto_param.iter().enumerate() { write_bnr(&mut doc, &format!("BNR_{}", i), p, &mut updated); }
    }
    if let Ok(d) = get_struct::<IqtDneParamRaw>(client, 'q', IQT_ITEM_DNE_PARAM, IQ_IOC_GET_DNE_PARAM, isp_id) {
        doc.set_pairs("DNE", &[
            ("enable", d.enable.to_string()),
            ("le_enable", d.le_enable.to_string()),
            ("mode", d.mode.to_string()),
            ("le_sel", d.le_sel.to_string()),
            ("reduce_ratio", d.reduce_ratio.to_string()),
            ("le_lut_l", join_csv(&d.le_lut_l)),
            ("le_lut_r", join_csv(&d.le_lut_r)),
        ], &mut updated);
        let write_d = |doc: &mut CfgDoc, sec: &str, p: &IqDneTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("effect", p.effect.to_string()),
                ("motion_value_s", p.motion_value_s.to_string()),
                ("motion_value_t", p.motion_value_t.to_string()),
                ("motion_value_m", p.motion_value_m.to_string()),
                ("ee_str_s", p.ee_str_s.to_string()),
                ("blend_gain_s", p.blend_gain_s.to_string()),
                ("blend_gain_t", p.blend_gain_t.to_string()),
                ("blend_gain_m", p.blend_gain_m.to_string()),
                ("blend_gain_lut", join_csv(&p.blend_gain_lut)),
                ("blend_thr_lut", join_csv(&p.blend_thr_lut)),
            ], cnt);
        };
        write_d(&mut doc, "DNE_M", &d.manual_param, &mut updated);
        for (i, p) in d.auto_param.iter().enumerate() { write_d(&mut doc, &format!("DNE_{}", i), p, &mut updated); }
    }
    if let Ok(nr3) = get_struct::<Iqt3dnrParam>(client, 'q', IQT_ITEM_3DNR_PARAM, IQ_IOC_GET_3DNR, isp_id) {
        doc.set_pairs("3DNR", &[
            ("enable", nr3.enable.to_string()),
            ("fcvg_enable", nr3.fcvg_enable.to_string()),
            ("ms_adj_enable", nr3.ms_adj_enable.to_string()),
            ("mode", nr3.mode.to_string()),
        ], &mut updated);
        let write_3d = |doc: &mut CfgDoc, sec: &str, p: &Iq3dnrTuneParam, cnt: &mut usize| {
            doc.set_pairs(sec, &[
                ("pf_str", p.pf_str.to_string()),
                ("cost_blend", p.cost_blend.to_string()),
                ("sad_penalty", join_csv(&p.sad_penalty)),
                ("detail_penalty", join_csv(&p.detail_penalty)),
                ("switch_th", join_csv(&p.switch_th)),
                ("switch_rto", p.switch_rto.to_string()),
                ("probability", p.probability.to_string()),
                ("sad_base", join_csv(&p.sad_base)),
                ("sad_coefa", join_csv(&p.sad_coefa)),
                ("sad_coefb", join_csv(&p.sad_coefb)),
                ("sad_std", join_csv(&p.sad_std)),
                ("fth", join_csv(&p.fth)),
                ("mv_th", p.mv_th.to_string()),
                ("mix_ratio", join_csv(&p.mix_ratio)),
                ("ds_th", p.ds_th.to_string()),
                ("blur_eth", p.blur_eth.to_string()),
                ("luma_residue_th", join_csv(&p.luma_residue_th)),
                ("chroma_residue_th", p.chroma_residue_th.to_string()),
                ("tf0_blur_str", join_csv(&p.tf0_blur_str)),
                ("tf0_blur_estr", p.tf0_blur_estr.to_string()),
                ("tf0_y_str", join_csv(&p.tf0_y_str)),
                ("tf0_c_str", join_csv(&p.tf0_c_str)),
                ("tf0_u_th", p.tf0_u_th.to_string()),
                ("tf0_v_th", p.tf0_v_th.to_string()),
                ("tf0_uv_ratio", join_csv(&p.tf0_uv_ratio)),
                ("pre_filter_str", join_csv(&p.pre_filter_str)),
                ("pre_filter_rto", join_csv(&p.pre_filter_rto)),
                ("snr_base_th", p.snr_base_th.to_string()),
                ("tnr_base_th", p.tnr_base_th.to_string()),
                ("freq_wet", join_csv(&p.freq_wet)),
                ("luma_wet", join_csv(&p.luma_wet)),
                ("snr_str", join_csv(&p.snr_str)),
                ("tnr_str", join_csv(&p.tnr_str)),
                ("luma_3d_lut", join_csv(&p.luma_3d_lut)),
                ("luma_3d_rto", join_csv(&p.luma_3d_rto)),
                ("chroma_3d_lut", join_csv(&p.chroma_3d_lut)),
                ("chroma_3d_rto", join_csv(&p.chroma_3d_rto)),
                ("luma_comp_str", p.luma_comp_str.to_string()),
                ("fcvg_start_point", p.fcvg_start_point.to_string()),
                ("fcvg_step_size", p.fcvg_step_size.to_string()),
                ("motion_sat_ratio", p.motion_sat_ratio.to_string()),
                ("cshk_th", join_csv(&p.cshk_th)),
                ("cshk_val", join_csv(&p.cshk_val)),
                ("dc_ratio0", p.dc_ratio0.to_string()),
                ("dc_ratio1", p.dc_ratio1.to_string()),
                ("ms_adj_th", join_csv(&p.ms_adj_th)),
            ], cnt);
        };
        write_3d(&mut doc, "3DNR_M", &nr3.manual_param, &mut updated);
        for (i, p) in nr3.auto_param.iter().enumerate() { write_3d(&mut doc, &format!("3DNR_{}", i), p, &mut updated); }
    }

    doc.save(out_path)?;
    Ok(json!({
        "base": base_path.display().to_string(),
        "output": out_path.display().to_string(),
        "updated_keys": updated,
    }))
}

pub fn diff_cfg(path_a: &Path, path_b: &Path) -> Result<Value> {
    let a = CfgDoc::load(path_a)?.to_map();
    let b = CfgDoc::load(path_b)?.to_map();
    let mut diffs = Vec::new();
    for ((sec, key), va) in &a {
        match b.get(&(sec.clone(), key.clone())) {
            Some(vb) if vb != va => diffs.push(json!({ "section": sec, "key": key, "a": va, "b": vb })),
            None => diffs.push(json!({ "section": sec, "key": key, "a": va, "b": null })),
            _ => {}
        }
    }
    for ((sec, key), vb) in &b {
        if !a.contains_key(&(sec.clone(), key.clone())) {
            diffs.push(json!({ "section": sec, "key": key, "a": null, "b": vb }));
        }
    }
    Ok(json!({
        "a": path_a.display().to_string(),
        "b": path_b.display().to_string(),
        "diff_count": diffs.len(),
        "diffs": diffs,
    }))
}
