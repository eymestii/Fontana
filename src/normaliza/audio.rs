use crate::fuente::{Contenido, Muestra};
use super::FrameAudio;

pub fn procesar(muestra: Muestra) -> Option<FrameAudio> {
    match muestra.contenido {
        Contenido::Audio { datos, canales, hz } => Some(FrameAudio {
            fuente: muestra.fuente,
            secuencia: muestra.secuencia,
            pts: muestra.pts,
            hz,
            canales,
            datos,
        }),
        _ => None,
    }
}
