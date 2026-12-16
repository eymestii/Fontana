use crate::codifica::{Paquete, PaqueteAudio};

pub enum Dato {
    Video(Paquete),
    Audio(PaqueteAudio),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecAudio {
    Opus,
    Aac,
}

#[derive(Clone, Debug)]
pub enum Destino {
    Archivo(String),
    Srt(String),
    Rtmp(String),
}

impl Destino {
    pub fn desde(texto: &str) -> Self {
        let t = texto.to_string();
        if t.starts_with("srt://") {
            Destino::Srt(t)
        } else if t.starts_with("rtmp://") || t.starts_with("rtmps://") {
            Destino::Rtmp(t)
        } else {
            Destino::Archivo(t)
        }
    }

    pub fn url(&self) -> &str {
        match self {
            Destino::Archivo(u) | Destino::Srt(u) | Destino::Rtmp(u) => u,
        }
    }

    pub fn formato(&self) -> &'static str {
        match self {
            Destino::Archivo(_) => "matroska",
            Destino::Srt(_) => "mpegts",
            Destino::Rtmp(_) => "flv",
        }
    }

    pub fn audio(&self) -> CodecAudio {
        match self {
            Destino::Archivo(_) => CodecAudio::Opus,
            Destino::Srt(_) | Destino::Rtmp(_) => CodecAudio::Aac,
        }
    }

    pub fn en_vivo(&self) -> bool {
        !matches!(self, Destino::Archivo(_))
    }
}
