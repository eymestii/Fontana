use std::time::Duration;

pub type Resultado<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

#[derive(Clone, Copy, Debug)]
pub enum Preset {
    P1,
    P2,
    P3,
    P4,
    P5,
    P6,
    P7,
}

#[derive(Clone, Copy, Debug)]
pub struct Configuracion {
    pub codec: Codec,
    pub preset: Preset,
    pub baja_latencia: bool,
    pub bitrate: u32,
    pub gop: u32,
    pub fps: u32,
}

impl Configuracion {
    pub fn grabacion(codec: Codec, fps: u32) -> Self {
        Self {
            codec,
            preset: Preset::P5,
            baja_latencia: false,
            bitrate: 20_000_000,
            gop: fps * 2,
            fps,
        }
    }

    pub fn streaming(codec: Codec, fps: u32) -> Self {
        Self {
            codec,
            preset: Preset::P1,
            baja_latencia: true,
            bitrate: 8_000_000,
            gop: fps * 2,
            fps,
        }
    }
}

#[derive(Debug)]
pub struct Paquete {
    pub pts: Duration,
    pub clave: bool,
    pub datos: Vec<u8>,
}
