use std::{ffi::c_void, mem};

use super::{
    enlace::*,
    tipos::{Configuracion, Resultado},
};

pub struct Plantilla {
    pub config: NV_ENC_CONFIG,
    pub tuning: u32,
}

pub unsafe fn construir(
    fl: &NV_ENCODE_API_FUNCTION_LIST,
    enc: *mut c_void,
    cfg: &Configuracion,
) -> Resultado<Plantilla> {
    let mut pre: NV_ENC_PRESET_CONFIG = mem::zeroed();
    pre.version = v_bit(5);
    pre.presetCfg.version = v_bit(9);
    let tuning = if cfg.baja_latencia {
        NV_ENC_TUNING_INFO_NV_ENC_TUNING_INFO_LOW_LATENCY
    } else {
        NV_ENC_TUNING_INFO_NV_ENC_TUNING_INFO_HIGH_QUALITY
    };
    revisar(
        api!(fl, nvEncGetEncodePresetConfigEx)(
            enc,
            cfg.codec.guid(),
            cfg.preset.guid(),
            tuning,
            &mut pre,
        ),
        "nvEncGetEncodePresetConfigEx",
    )?;
    pre.presetCfg.gopLength = cfg.gop.max(1);
    pre.presetCfg.frameIntervalP = 1; // IPPP: sin reordenación
    pre.presetCfg.rcParams.rateControlMode = _NV_ENC_PARAMS_RC_MODE_NV_ENC_PARAMS_RC_CBR;
    pre.presetCfg.rcParams.averageBitRate = cfg.bitrate;
    pre.presetCfg.rcParams.maxBitRate = cfg.bitrate;
    pre.presetCfg.rcParams.vbvBufferSize = cfg.bitrate / 2;

    Ok(Plantilla {
        config: pre.presetCfg,
        tuning,
    })
}
