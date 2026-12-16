use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum FormatoVideo {
    Nv12,
}

#[derive(Debug)]
pub struct FrameVideo {
    pub fuente: u32,
    pub secuencia: u64,
    pub pts: Duration,
    pub ancho: u32,
    pub alto: u32,
    pub stride: u32,
    pub formato: FormatoVideo,
    pub datos: Vec<u8>,
}

#[derive(Debug)]
pub struct FrameAudio {
    pub fuente: u32,
    pub secuencia: u64,
    pub pts: Duration,
    pub hz: u32,
    pub canales: u16,
    pub datos: Vec<f32>,
}
