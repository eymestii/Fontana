use crate::fuente::{
    Contenido,
    Formato,
    Muestra,
};

use super::{
    FrameVideo,
    FormatoVideo,
};

pub fn procesar(
    muestra: Muestra,
) -> Option<FrameVideo> {
    let (datos, ancho, alto, stride, formato) = match muestra.contenido {
        Contenido::Video { datos, ancho, alto, stride, formato } => {
            (datos, ancho, alto, stride, formato)
        }
        _ => return None,
    };
    let (datos, stride) = match formato {
        Formato::Nv12 => (datos, stride),
        Formato::Bgrx => (
            super::conversor::bgrx_a_nv12(
                &datos,
                ancho,
                alto,
                stride as usize,
            ),
            ancho & !1,
        ),
    };
    Some(FrameVideo {
        fuente: muestra.fuente,
        secuencia: muestra.secuencia,
        pts: muestra.pts,
        ancho,
        alto,
        stride,
        formato: FormatoVideo::Nv12,
        datos,
    })
}
