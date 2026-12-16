use std::time::Duration;

use opus::{Application, Bitrate, Channels, Encoder};

use super::tipos::Resultado;
use crate::normaliza::tipos::FrameAudio;

const HZ: u64 = 48_000;
const CANALES: usize = 2;
const MUESTRAS: usize = 960;
const BLOQUE: usize = MUESTRAS * CANALES;

#[derive(Debug)]
pub struct PaqueteAudio {
    pub pts: Duration,
    pub datos: Vec<u8>,
}

pub trait CodificaAudio {
    fn codificar(&mut self, frame: &FrameAudio) -> Resultado<Vec<PaqueteAudio>>;
}

pub struct CodificadorAudio {
    enc: Encoder,
    pendiente: Vec<f32>,
    pts: Duration,
}

fn duracion(muestras: usize) -> Duration {
    Duration::from_nanos(muestras as u64 * 1_000_000_000 / HZ)
}

impl CodificadorAudio {
    pub fn nuevo(bitrate: i32) -> Resultado<Self> {
        let mut enc = Encoder::new(HZ as u32, Channels::Stereo, Application::Audio)
            .map_err(|e| e.to_string())?;
        enc.set_bitrate(Bitrate::Bits(bitrate))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            enc,
            pendiente: Vec::new(),
            pts: Duration::ZERO,
        })
    }
}

impl CodificaAudio for CodificadorAudio {
    fn codificar(&mut self, frame: &FrameAudio) -> Resultado<Vec<PaqueteAudio>> {
        if u64::from(frame.hz) != HZ || usize::from(frame.canales) != CANALES {
            return Err(format!(
                "audio {} Hz {} ch: se esperaba {HZ} Hz {CANALES} ch",
                frame.hz, frame.canales
            ));
        }
        let pcm = &frame.datos[..];
        let pts = frame.pts;
        if pcm.len() % CANALES != 0 {
            return Err(format!("PCM estéreo incompleto: {} valores", pcm.len()));
        }
        let esperado = self.pts + duracion(self.pendiente.len() / CANALES);
        let salto = if pts > esperado { pts - esperado } else { esperado - pts };
        if self.pendiente.is_empty() || salto > Duration::from_millis(5) {
            self.pendiente.clear();
            self.pts = pts;
        }
        self.pendiente.extend_from_slice(pcm);
        let mut salida = Vec::new();
        while self.pendiente.len() >= BLOQUE {
            let mut datos = vec![0u8; 4000];
            let n = self
                .enc
                .encode_float(&self.pendiente[..BLOQUE], &mut datos)
                .map_err(|e| e.to_string())?;
            datos.truncate(n);
            salida.push(PaqueteAudio { pts: self.pts, datos });
            self.pendiente.drain(..BLOQUE);
            self.pts += duracion(MUESTRAS);
        }
        Ok(salida)
    }
}
