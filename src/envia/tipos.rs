use crate::codifica::{Paquete, PaqueteAudio};

pub enum Dato {
    Video(Paquete),
    Audio(PaqueteAudio),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecAudio {
    Opus,
}

#[derive(Clone, Debug)]
pub enum Destino {
    Archivo(String),
}

impl Destino {
    pub fn desde(texto: &str) -> Self {
        Destino::Archivo(texto.to_string())
    }

    pub fn url(&self) -> &str {
        let Destino::Archivo(ruta) = self;
        ruta
    }

    pub fn audio(&self) -> CodecAudio {
        CodecAudio::Opus
    }
}
