use std::time::Instant;

use cpal::traits::{
DeviceTrait, 
HostTrait, 
StreamTrait
};

use super::{
Contenido, 
Emisor, 
IdFuente, 
Muestra
};

pub fn iniciar(
    indice: usize,
    id: IdFuente,
    tx: Emisor,
    inicio: Instant,
) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let dev = host
        .input_devices()?
        .nth(indice)
        .ok_or("micrófono no encontrado")?;
    let cfg = dev.default_input_config()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("formato {:?} no soportado", cfg.sample_format()).into());
    }
    let sc = cfg.config();
    let (canales, hz) = (sc.channels, sc.sample_rate);
    let mut seq = 0u64;

    let stream = dev.build_input_stream(
        sc,
        move |datos: &[f32], _| {
            let _ = tx.try_send(Muestra {
                fuente: id,
                secuencia: seq,
                pts: inicio.elapsed(),
                contenido: Contenido::Audio { datos: datos.to_vec(), canales, hz },
            });
            seq += 1;
        },
        |e| eprintln!("audio: {e}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
