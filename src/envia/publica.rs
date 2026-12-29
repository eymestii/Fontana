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
        let empaquetador = Empaquetador::nuevo(destino.url(), codec, ancho, alto)?;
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
