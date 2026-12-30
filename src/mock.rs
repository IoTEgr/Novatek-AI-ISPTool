use anyhow::Result;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::mem::size_of;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use crate::protocol::*;
use crate::structs::*;

struct MockState {
    isp_fd: i32,
    store: HashMap<u32, Vec<u8>>,
    size_isp: Vec<u8>,
    size_ae: Vec<u8>,
    size_awb: Vec<u8>,
    size_af: Vec<u8>,
    size_iq: Vec<u8>,
}

fn build_size_tab(count: usize, entries: &[(usize, usize)]) -> Vec<u8> {
    let mut buf = vec![0u8; count * 8];
    for &(item, sz) in entries {
        if item < count {
            buf[item * 8..item * 8 + 4].copy_from_slice(&(item as u32).to_le_bytes());
            buf[item * 8 + 4..item * 8 + 8].copy_from_slice(&(sz as u32).to_le_bytes());
        }
    }
    buf
}

impl MockState {
    fn new() -> Self {
        let size_isp = build_size_tab(80, &[
            (ISPT_ITEM_VERSION, 4), (ISPT_ITEM_SIZE_TAB, 640),
            (ISPT_ITEM_FUNC, size_of::<IsptFunc>()),
            (ISPT_ITEM_SENSOR_INFO, size_of::<IsptSensorInfo>()),
            (ISPT_ITEM_WAIT_VD, 12),
            (ISPT_ITEM_HISTO_DATA, size_of::<IsptHistoData>()),
        ]);
        let size_ae = build_size_tab(60, &[
            (AET_ITEM_VERSION, 4), (AET_ITEM_SIZE_TAB, 480), (AET_ITEM_RLD_CONFIG, 260),
            (AET_ITEM_FREQUENCY, size_of::<AetFrequencyMode>()),
            (AET_ITEM_METER, size_of::<AetMeterMode>()),
            (AET_ITEM_EV, 8),
            (AET_ITEM_EXPECT_LUM, size_of::<AetExpectLum>()),
            (AET_ITEM_LA_CLAMP, size_of::<AetLaClamp>()),
            (AET_ITEM_OVER_EXPOSURE, size_of::<AetOverExposure>()),
            (AET_ITEM_CONVERGENCE, size_of::<AetConvergence>()),
            (AET_ITEM_CURVE_GEN_MOVIE, size_of::<AetCurveGenMovie>()),
            (AET_ITEM_CURVE_GEN_PHOTO, size_of::<AetCurveGenPhoto>()),
            (AET_ITEM_METER_WIN, size_of::<AetMeterWindow>()),
            (AET_ITEM_LUM_GAMMA, size_of::<AetLumGamma>()),
            (AET_ITEM_SHDR, size_of::<AetShdr>()),
            (AET_ITEM_MANUAL, size_of::<AetManual>()),
            (AET_ITEM_STATUS, size_of::<AetStatusInfo>()),
            (AET_ITEM_SMART_IR, size_of::<AetSmartIr>()),
            (AET_ITEM_EXPT_BOUND, size_of::<AetExptBound>()),
            (AET_ITEM_GAIN_BOUND, size_of::<AetGainBound>()),
        ]);
        let size_awb = build_size_tab(60, &[
            (AWBT_ITEM_VERSION, 4), (AWBT_ITEM_SIZE_TAB, 480), (AWBT_ITEM_RLD_CONFIG, 260),
            (AWBT_ITEM_SCENE, 8),
            (AWBT_ITEM_WB_RATIO, size_of::<AwbtWbRatio>()),
            (AWBT_ITEM_CA_TH, size_of::<AwbtCaTh>()),
            (AWBT_ITEM_TH, size_of::<AwbtTh>()),
            (AWBT_ITEM_LV, size_of::<AwbtLv>()),
            (AWBT_ITEM_CT_WEIGHT, size_of::<AwbtCtWeight>()),
            (AWBT_ITEM_TARGET, size_of::<AwbtTarget>()),
            (AWBT_ITEM_CT_INFO, size_of::<AwbtCtInfo>()),
            (AWBT_ITEM_MWB_GAIN, size_of::<AwbtMwbGain>()),
            (AWBT_ITEM_CONVERGE, size_of::<AwbtConverge>()),
            (AWBT_ITEM_EXPAND_BLOCK, size_of::<AwbtExpandBlock>()),
            (AWBT_ITEM_MANUAL, size_of::<AwbtManual>()),
            (AWBT_ITEM_STATUS, size_of::<AwbtStatus>()),
            (AWBT_ITEM_LUMA_WEIGHT, size_of::<AwbtLumaWeight>()),
            (AWBT_ITEM_GRAY_WORLD_ENABLE, size_of::<AwbtGrayWorldEnable>()),
        ]);
        let size_af = build_size_tab(50, &[
            (AFT_ITEM_VERSION, 4), (AFT_ITEM_SIZE_TAB, 400), (AFT_ITEM_RLD_CONFIG, 260),
            (AFT_ITEM_ENABLE, size_of::<AftEnable>()),
            (AFT_ITEM_ALG_METHOD, size_of::<AftAlgMethod>()),
            (AFT_ITEM_SHOT_MODE, size_of::<AftShotMode>()),
            (AFT_ITEM_SEARCH_DIR, size_of::<AftSearchDir>()),
            (AFT_ITEM_SKIP_FRAME, size_of::<AftSkipFrame>()),
            (AFT_ITEM_THRES, size_of::<AftThres>()),
            (AFT_ITEM_STEP_SIZE, size_of::<AftStepSize>()),
            (AFT_ITEM_MAX_COUNT, size_of::<AftMaxCount>()),
            (AFT_ITEM_WIN_WEIGHT, size_of::<AftWinWeight>()),
            (AFT_ITEM_VA_STA, size_of::<AftVaSta>()),
            (AFT_ITEM_RETRIGGER, size_of::<AftRetrigger>()),
            (AFT_ITEM_EXEC_STATUS, size_of::<AftExecSts>()),
        ]);
        let size_iq = build_size_tab(99, &[
            (IQT_ITEM_VERSION, 4), (IQT_ITEM_SIZE_TAB, 792), (IQT_ITEM_RLD_CONFIG, 260),
            (IQT_ITEM_NR_LV, 8), (IQT_ITEM_SHARPNESS_LV, 8), (IQT_ITEM_SATURATION_LV, 8),
            (IQT_ITEM_CONTRAST_LV, 8), (IQT_ITEM_BRIGHTNESS_LV, 8), (IQT_ITEM_NIGHT_MODE, 8),
            (IQT_ITEM_YCC_FORMAT, 8), (IQT_ITEM_IMAGEEFFECT, 8), (IQT_ITEM_HUE_SHIFT, 8),
            (IQT_ITEM_TONE_LV, 8), (IQT_ITEM_3DNR_LV, 8), (IQT_ITEM_GAMMA_LV, 8),
            (IQT_ITEM_OB_PARAM, size_of::<IqtObParam>()),
            (IQT_ITEM_NR_PARAM, size_of::<IqtNrParam>()),
            (IQT_ITEM_CFA_PARAM, size_of::<IqtCfaParam>()),
            (IQT_ITEM_LCA_PARAM, size_of::<IqtLcaParam>()),
            (IQT_ITEM_GAMMA_PARAM, size_of::<IqtGammaParamRaw>()),
            (IQT_ITEM_CCM_PARAM, size_of::<IqtCcmParam>()),
            (IQT_ITEM_COLOR_PARAM, size_of::<IqtColorParam>()),
            (IQT_ITEM_CONTRAST_PARAM, size_of::<IqtContrastParam>()),
            (IQT_ITEM_EDGE_PARAM, size_of::<IqtEdgeParam>()),
            (IQT_ITEM_3DNR_PARAM, size_of::<Iqt3dnrParam>()),
            (IQT_ITEM_3DNR_MISC_PARAM, size_of::<Iqt3dnrMiscParam>()),
            (IQT_ITEM_PFR_PARAM, size_of::<IqtPfrParam>()),
            (IQT_ITEM_WDR_PARAM, size_of::<IqtWdrParamRaw>()),
            (IQT_ITEM_WDR_ENH_PARAM, size_of::<IqtWdrEnhParam>()),
            (IQT_ITEM_DEFOG_PARAM, size_of::<IqtDefogParam>()),
            (IQT_ITEM_SHDR_PARAM, size_of::<IqtShdrParam>()),
            (IQT_ITEM_POST_SHARPEN_2_PARAM, size_of::<IqtPostSharpen2Param>()),
            (IQT_ITEM_CST_PARAM, size_of::<IqtCstParam>()),
            (IQT_ITEM_YCURVE_PARAM, size_of::<IqtYcurveParam>()),
            (IQT_ITEM_TONE_PARAM, size_of::<IqtToneParamRaw>()),
            (IQT_ITEM_BNR_PARAM, size_of::<IqtBnrParam>()),
            (IQT_ITEM_DNE_PARAM, size_of::<IqtDneParamRaw>()),
            (IQT_ITEM_SMOOTH_PARAM, size_of::<IqtSmoothParam>()),
        ]);

        let mut store = HashMap::new();
        for ioc in [
            IQ_IOC_GET_NR_LV, IQ_IOC_GET_SHARPNESS_LV, IQ_IOC_GET_SATURATION_LV,
            IQ_IOC_GET_CONTRAST_LV, IQ_IOC_GET_BRIGHTNESS_LV, IQ_IOC_GET_TONE_LV,
            IQ_IOC_GET_3DNR_LV, IQ_IOC_GET_GAMMA_LV,
        ] {
            store.insert(ioc, IsptUiLevel { id: 0, value: 100 }.to_bytes());
        }
        for ioc in [IQ_IOC_GET_NIGHT_MODE, IQ_IOC_GET_YCC_FORMAT, IQ_IOC_GET_IMAGEEFFECT, IQ_IOC_GET_HUE_SHIFT] {
            store.insert(ioc, IsptUiLevel { id: 0, value: 0 }.to_bytes());
        }
        let mut histo = IsptHistoData::default();
        histo.valid = 1;
        histo.histo_rslt.hist_stcs_pre_wdr[64] = 1000;
        store.insert(ISP_IOC_GET_HISTO_DATA, histo.to_bytes());

        // AE defaults
        store.insert(AE_IOC_GET_FREQUENCY, AetFrequencyMode::default().to_bytes());
        store.insert(AE_IOC_GET_METER, AetMeterMode::default().to_bytes());
        store.insert(AE_IOC_GET_EV, IsptUiLevel { id: 0, value: 16 }.to_bytes());
        let mut ae_st = AetStatusInfo::default();
        ae_st.status_info.lv = 950;
        ae_st.status_info.lv_base = 100;
        ae_st.status_info.lum = 44;
        ae_st.status_info.expect_lum = 46;
        ae_st.status_info.expotime = [16666, 0];
        ae_st.status_info.iso_gain = [200, 0];
        ae_st.status_info.fps = 3000;
        store.insert(AE_IOC_GET_STATUS, ae_st.to_bytes());
        let mut ae_lum = AetExpectLum::default();
        ae_lum.expect_lum.lum_mov = 46;
        ae_lum.expect_lum.lum_photo = 64;
        ae_lum.expect_lum.tab_ratio_mov = [100; AEALG_DYNAMIC_LV_NUM];
        store.insert(AE_IOC_GET_EXPECT_LUM, ae_lum.to_bytes());
        store.insert(AE_IOC_GET_LA_CLAMP, AetLaClamp::default().to_bytes());
        store.insert(AE_IOC_GET_OVER_EXPOSURE, AetOverExposure::default().to_bytes());
        store.insert(AE_IOC_GET_CONVERGENCE, AetConvergence::default().to_bytes());
        let mut cgm = AetCurveGenMovie::default();
        cgm.node_num = 4;
        cgm.iso_max = 25600;
        store.insert(AE_IOC_GET_CURVE_GEN_MOVIE, cgm.to_bytes());
        store.insert(AE_IOC_GET_CURVE_GEN_PHOTO, AetCurveGenPhoto::default().to_bytes());
        store.insert(AE_IOC_GET_METER_WIN, AetMeterWindow::default().to_bytes());
        store.insert(AE_IOC_GET_LUM_GAMMA, AetLumGamma::default().to_bytes());
        store.insert(AE_IOC_GET_SHDR, AetShdr::default().to_bytes());
        store.insert(AE_IOC_GET_MANUAL, AetManual::default().to_bytes());
        store.insert(AE_IOC_GET_SMART_IR, AetSmartIr::default().to_bytes());
        store.insert(AE_IOC_GET_EXPT_BOUND, AetExptBound::default().to_bytes());
        store.insert(AE_IOC_GET_GAIN_BOUND, AetGainBound::default().to_bytes());

        // AWB defaults
        store.insert(AWB_IOC_GET_SCENE, IsptUiLevel { id: 0, value: 0 }.to_bytes());
        store.insert(AWB_IOC_GET_USER_RATIO, AwbtWbRatio { id: 0, r: 100, b: 100 }.to_bytes());
        let mut awb_st = AwbtStatus::default();
        awb_st.status.cur_r_gain = 420;
        awb_st.status.cur_g_gain = 256;
        awb_st.status.cur_b_gain = 512;
        awb_st.status.cur_ct = 5200;
        store.insert(AWB_IOC_GET_STATUS, awb_st.to_bytes());
        store.insert(AWB_IOC_GET_CA_TH, AwbtCaTh::default().to_bytes());
        store.insert(AWB_IOC_GET_TH, AwbtTh::default().to_bytes());
        store.insert(AWB_IOC_GET_LV, AwbtLv::default().to_bytes());
        store.insert(AWB_IOC_GET_CT_WEIGHT, AwbtCtWeight::default().to_bytes());
        store.insert(AWB_IOC_GET_TARGET, AwbtTarget::default().to_bytes());
        store.insert(AWB_IOC_GET_CT_INFO, AwbtCtInfo::default().to_bytes());
        store.insert(AWB_IOC_GET_MWB_GAIN, AwbtMwbGain::default().to_bytes());
        store.insert(AWB_IOC_GET_CONVERGE, AwbtConverge::default().to_bytes());
        store.insert(AWB_IOC_GET_EXPAND_BLOCK, AwbtExpandBlock::default().to_bytes());
        store.insert(AWB_IOC_GET_MANUAL, AwbtManual::default().to_bytes());
        store.insert(AWB_IOC_GET_LUMA_WEIGHT, AwbtLumaWeight::default().to_bytes());
        store.insert(AWB_IOC_GET_GRAY_WORLD_ENABLE, AwbtGrayWorldEnable::default().to_bytes());

        // AF defaults
        store.insert(AF_IOC_GET_ENABLE, AftEnable::default().to_bytes());
        store.insert(AF_IOC_GET_ALG_METHOD, AftAlgMethod::default().to_bytes());
        store.insert(AF_IOC_GET_SHOT_MODE, AftShotMode::default().to_bytes());
        store.insert(AF_IOC_GET_SEARCH_DIR, AftSearchDir::default().to_bytes());
        store.insert(AF_IOC_GET_SKIP_FRAME, AftSkipFrame::default().to_bytes());
        store.insert(AF_IOC_GET_THRES, AftThres::default().to_bytes());
        store.insert(AF_IOC_GET_STEP_SIZE, AftStepSize::default().to_bytes());
        store.insert(AF_IOC_GET_MAX_COUNT, AftMaxCount::default().to_bytes());
        store.insert(AF_IOC_GET_WIN_WEIGHT, AftWinWeight::default().to_bytes());
        store.insert(AF_IOC_GET_VA_STA, AftVaSta::default().to_bytes());
        store.insert(AF_IOC_GET_EXEC_STS, AftExecSts::default().to_bytes());

        // IQ defaults
        let mut color = IqtColorParam::default();
        color.enable = 1;
        color.manual_param.c_con = 128;
        color.auto_param[0].c_con = 128;
        store.insert(IQ_IOC_GET_COLOR, color.to_bytes());
        let mut contrast = IqtContrastParam::default();
        contrast.enable = 1;
        contrast.manual_param.y_con = 128;
        contrast.auto_param[0].y_con = 128;
        store.insert(IQ_IOC_GET_CONTRAST, contrast.to_bytes());
        let mut edge = IqtEdgeParam::default();
        edge.enable = 1;
        edge.manual_param.edge_enh_p = 128;
        edge.manual_param.edge_enh_n = 128;
        store.insert(IQ_IOC_GET_EDGE, edge.to_bytes());

        store.insert(IQ_IOC_GET_OB, IqtObParam::default().to_bytes());
        store.insert(IQ_IOC_GET_NR, IqtNrParam::default().to_bytes());
        store.insert(IQ_IOC_GET_CFA, IqtCfaParam::default().to_bytes());
        store.insert(IQ_IOC_GET_LCA, IqtLcaParam::default().to_bytes());
        store.insert(IQ_IOC_GET_CCM, IqtCcmParam::default().to_bytes());
        store.insert(IQ_IOC_GET_3DNR, Iqt3dnrParam::default().to_bytes());
        store.insert(IQ_IOC_GET_3DNR_MISC, Iqt3dnrMiscParam::default().to_bytes());
        store.insert(IQ_IOC_GET_PFR, IqtPfrParam::default().to_bytes());
        store.insert(IQ_IOC_GET_DEFOG, IqtDefogParam::default().to_bytes());
        store.insert(IQ_IOC_GET_SHDR, IqtShdrParam::default().to_bytes());
        store.insert(IQ_IOC_GET_POST_SHARPEN_2, IqtPostSharpen2Param::default().to_bytes());
        store.insert(IQ_IOC_GET_CST, IqtCstParam::default().to_bytes());
        store.insert(IQ_IOC_GET_YCURVE, IqtYcurveParam::default().to_bytes());
        store.insert(IQ_IOC_GET_WDR_ENH, IqtWdrEnhParam::default().to_bytes());
        store.insert(IQ_IOC_GET_BNR_PARAM, IqtBnrParam::default().to_bytes());
        store.insert(IQ_IOC_GET_SMOOTH_PARAM, IqtSmoothParam::default().to_bytes());
        store.insert(IQ_IOC_GET_GAMMA, vec![0u8; size_of::<IqtGammaParamRaw>()]);
        store.insert(IQ_IOC_GET_TONE, vec![0u8; size_of::<IqtToneParamRaw>()]);
        store.insert(IQ_IOC_GET_WDR, vec![0u8; size_of::<IqtWdrParamRaw>()]);
        store.insert(IQ_IOC_GET_DNE_PARAM, vec![0u8; size_of::<IqtDneParamRaw>()]);

        Self { isp_fd: -1, store, size_isp, size_ae, size_awb, size_af, size_iq }
    }
}

fn get_to_set_map(set_ioc: u32) -> u32 {
    (set_ioc & 0x3FFF_FFFF) | 0xC000_0000
}

fn handle_client(mut stream: TcpStream, state: Arc<Mutex<MockState>>) -> Result<()> {
    let _ = stream.set_nodelay(true);
    loop {
        let mut cbw = [0u8; 32];
        if stream.read_exact(&mut cbw).is_err() {
            break;
        }
        let tag = u32::from_le_bytes(cbw[4..8].try_into().unwrap());
        let tx_len = u32::from_le_bytes(cbw[8..12].try_into().unwrap());
        let cmd_type = cbw[12];
        let subcmd = u32::from_le_bytes(cbw[15..19].try_into().unwrap());

        let mut in_data = Vec::new();
        if (cmd_type == 0x02 || (cmd_type & 0x40) != 0) && tx_len > 0 {
            in_data.resize(tx_len as usize, 0);
            stream.read_exact(&mut in_data)?;
        }

        let mut resp = vec![0u8; if (cmd_type & 0x80) != 0 { tx_len as usize } else { 0 }];
        let mut status: u8 = 0;

        {
            let mut st = state.lock().unwrap();
            match (cmd_type, subcmd) {
                (0x81, 0) => resp[..4].copy_from_slice(&0x0009_0608u32.to_le_bytes()),
                (0x81, 1) => resp[..4].copy_from_slice(b"ISPD"),
                (0x81, 2) => resp[..4].copy_from_slice(&st.isp_fd.to_le_bytes()),
                (0x41, 3) => st.isp_fd = 5,
                (0xC2, ISP_IOC_GET_VERSION) | (0xC2, AE_IOC_GET_VERSION) | (0xC2, AWB_IOC_GET_VERSION)
                | (0xC2, AF_IOC_GET_VERSION) | (0xC2, IQ_IOC_GET_VERSION) => {
                    resp[..4].copy_from_slice(&0x0100_0000u32.to_le_bytes());
                }
                (0xC2, ISP_IOC_GET_SIZE_TAB) => resp.copy_from_slice(&st.size_isp),
                (0xC2, AE_IOC_GET_SIZE_TAB) => resp.copy_from_slice(&st.size_ae),
                (0xC2, AWB_IOC_GET_SIZE_TAB) => resp.copy_from_slice(&st.size_awb),
                (0xC2, AF_IOC_GET_SIZE_TAB) => resp.copy_from_slice(&st.size_af),
                (0xC2, IQ_IOC_GET_SIZE_TAB) => resp.copy_from_slice(&st.size_iq),
                (0xC2, ISP_IOC_GET_FUNC) => {
                    let mut f = IsptFunc::default();
                    f.valid = 1;
                    f.func_info.sie_valid = 1;
                    f.func_info.ipp_valid = 1;
                    f.func_info.ae_valid = 1;
                    f.func_info.awb_valid = 1;
                    f.func_info.af_valid = 1;
                    f.func_info.yuv_out_ch[0] = USize { w: 3840, h: 2160 };
                    f.func_info.yuv_out_ch[1] = USize { w: 640, h: 360 };
                    resp.copy_from_slice(&f.to_bytes());
                }
                (0xC2, ISP_IOC_GET_SENSOR_INFO) => {
                    let mut si = IsptSensorInfo::default();
                    let name = b"sen_mock_gc8602";
                    si.name[0][..name.len()].copy_from_slice(name);
                    si.valid = 1;
                    resp.copy_from_slice(&si.to_bytes());
                }
                (0xC2, ISP_IOC_GET_WAIT_VD) => resp.copy_from_slice(&in_data),
                (0xC2, cmd) => {
                    if let Some(buf) = st.store.get(&cmd) {
                        resp.copy_from_slice(buf);
                    } else {
                        status = 1;
                    }
                }
                (0x02, cmd) => {
                    if cmd == AE_IOC_RLD_CONFIG || cmd == AWB_IOC_RLD_CONFIG || cmd == IQ_IOC_RLD_CONFIG
                        || cmd == AF_IOC_RLD_CONFIG || cmd == AF_IOC_SET_RETRIGGER
                    {
                        // no-op success
                    } else if let Some(buf) = st.store.get_mut(&get_to_set_map(cmd)) {
                        if buf.len() == in_data.len() {
                            buf.copy_from_slice(&in_data);
                        } else {
                            status = 2;
                        }
                    } else {
                        status = 1;
                    }
                }
                _ => status = 1,
            }
        }

        if (cmd_type & 0x80) != 0 && !resp.is_empty() {
            stream.write_all(&resp)?;
        }
        let mut csw = [0u8; 16];
        csw[0..4].copy_from_slice(SIG_CSW);
        csw[4..8].copy_from_slice(&tag.to_le_bytes());
        csw[12] = status;
        stream.write_all(&csw)?;
    }
    Ok(())
}

pub fn run_mock_server(port: u16) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let state = Arc::new(Mutex::new(MockState::new()));
    eprintln!("Mock isp_demon listening on 127.0.0.1:{}", port);
    for conn in listener.incoming() {
        let stream = conn?;
        let st = Arc::clone(&state);
        std::thread::spawn(move || { let _ = handle_client(stream, st); });
    }
    Ok(())
}

#[cfg(test)]
pub fn spawn_mock_server_ephemeral() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let state = Arc::new(Mutex::new(MockState::new()));
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if let Ok(stream) = conn {
                let st = Arc::clone(&state);
                std::thread::spawn(move || { let _ = handle_client(stream, st); });
            }
        }
    });
    port
}
