use std::time::Duration;

pub type IdFuente = u32;
pub type Emisor = tokio::sync::mpsc::Sender<Muestra>;

#[derive(Debug)]
pub struct Muestra {
    pub fuente: IdFuente,
    pub secuencia: u64,
    pub pts: Duration,
    pub contenido: Contenido,
}

#[derive(Debug)]
pub enum Contenido {
    Video { datos: Vec<u8>, ancho: u32, alto: u32, stride: u32, formato: Formato },
    Audio { datos: Vec<f32>, canales: u16, hz: u32 },
}

#[derive(Debug, Clone, Copy)]
pub enum Formato {
    Bgrx,
    Nv12,
}
