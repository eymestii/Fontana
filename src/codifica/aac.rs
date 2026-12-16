use std::time::Duration;

use ffmpeg_next::{
    self as ffmpeg,
    codec::{self, Id},
    format::{sample::Type, Sample},
    frame, ChannelLayout, Packet,
};

use super::{
    audio::{CodificaAudio, PaqueteAudio},
    tipos::Resultado,
};
use crate::normaliza::tipos::FrameAudio;

const HZ: u64 = 48_000;
const MUESTRAS: usize = 1024;
const FORMATO: Sample = Sample::F32(Type::Planar);

pub struct CodificadorAac {
    enc: ffmpeg::encoder::audio::Encoder,
    pendiente: Vec<f32>,
    base: Option<Duration>,
    posicion: i64,
}

impl CodificadorAac {
    pub fn nuevo(bitrate: usize) -> Resultado<Self> {
        ffmpeg::init().map_err(|e| e.to_string())?;
        let aac = ffmpeg::encoder::find(Id::AAC).ok_or("FFmpeg sin codificador AAC")?;
        let mut enc = codec::context::Context::new_with_codec(aac)
            .encoder()
            .audio()
            .map_err(|e| e.to_string())?;
        enc.set_rate(HZ as i32);
        enc.set_format(FORMATO);
        enc.set_channel_layout(ChannelLayout::STEREO);
        enc.set_bit_rate(bitrate);
        let enc = enc.open_as(aac).map_err(|e| e.to_string())?;
        Ok(Self {
            enc,
            pendiente: Vec::new(),
            base: None,
            posicion: 0,
        })
    }
}

impl CodificaAudio for CodificadorAac {
    fn codificar(&mut self, f: &FrameAudio) -> Resultado<Vec<PaqueteAudio>> {
        if u64::from(f.hz) != HZ || f.canales != 2 || f.datos.len() % 2 != 0 {
            return Err(format!("audio no admitido: {} Hz {} ch", f.hz, f.canales));
        }
        let base = *self.base.get_or_insert(f.pts);
        let llegada = (f.pts.saturating_sub(base).as_nanos() * u128::from(HZ) / 1_000_000_000) as i64;
        let esperada = self.posicion + (self.pendiente.len() / 2) as i64;
        if llegada - esperada > 240 {
            self.pendiente.clear();
            self.posicion = llegada;
        }
        self.pendiente.extend_from_slice(&f.datos);
        let mut salida = Vec::new();
        while self.pendiente.len() >= MUESTRAS * 2 {
            let mut cuadro = frame::Audio::new(FORMATO, MUESTRAS, ChannelLayout::STEREO);
            cuadro.set_rate(HZ as u32);
            cuadro.set_pts(Some(self.posicion));
            for canal in 0..2 {
                let plano = cuadro.plane_mut::<f32>(canal);
                for (i, m) in plano.iter_mut().enumerate() {
                    *m = self.pendiente[i * 2 + canal];
                }
            }
            self.enc.send_frame(&cuadro).map_err(|e| e.to_string())?;
            self.pendiente.drain(..MUESTRAS * 2);
            self.posicion += MUESTRAS as i64;
            let mut p = Packet::empty();
            while self.enc.receive_packet(&mut p).is_ok() {
                let muestras = p.pts().unwrap_or(0).max(0) as u64;
                salida.push(PaqueteAudio {
                    pts: base + Duration::from_nanos(muestras * 1_000_000_000 / HZ),
                    datos: p.data().unwrap_or_default().to_vec(),
                });
            }
        }
        Ok(salida)
    }
}
