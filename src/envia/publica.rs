use super::{
    empaqueta::{Empaquetador, PISTA_AUDIO, PISTA_VIDEO},
    tipos::{Dato, Destino},
};
use crate::codifica::{Codec, Resultado};

pub struct Publicador {
    empaquetador: Empaquetador,
}

impl Publicador {
    pub fn nuevo(destino: &Destino, codec: Codec, ancho: u32, alto: u32) -> Resultado<Self> {
        if matches!(destino, Destino::Rtmp(_)) && codec != Codec::H264 {
            return Err("RTMP: usa H.264".into());
        }
        if matches!(destino, Destino::Srt(_)) && codec == Codec::Av1 {
            return Err("SRT (MPEG-TS): usa H.264 o HEVC".into());
        }
        let empaquetador = Empaquetador::nuevo(
            destino.url(),
            destino.formato(),
            codec,
            destino.audio(),
            ancho,
            alto,
        )?;
        Ok(Self { empaquetador })
    }

    pub fn publicar(&mut self, dato: Dato) -> Resultado<()> {
        let e = &mut self.empaquetador;
        match dato {
            Dato::Video(p) => {
                if !e.abierto() {
                    if !p.clave {
                        return Ok(());
                    }
                    e.abrir(&p.datos)?;
                }
                e.escribir(PISTA_VIDEO, p.pts.as_micros() as i64, p.clave, &p.datos)
            }
            Dato::Audio(p) if e.abierto() => {
                e.escribir(PISTA_AUDIO, p.pts.as_micros() as i64, true, &p.datos)
            }
            Dato::Audio(_) => Ok(()),
        }
    }

    pub fn cerrar(self) -> Resultado<()> {
        self.empaquetador.cerrar()
    }
}
