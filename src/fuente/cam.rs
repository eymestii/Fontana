use std::{
    io,
    thread,
    time::Instant,
};

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use v4l::{
    buffer::Type,
    io::{
        mmap::Stream,
        traits::CaptureStream,
    },
    video::{
        capture::Parameters,
        Capture,
    },
    Device,
    Format,
    FourCC,
};

use super::{
    Contenido,
    Emisor,
    Formato,
    IdFuente,
    Muestra,
};

pub struct CamaraActiva {
    parar: Arc<AtomicBool>,
    hilo: Option<thread::JoinHandle<()>>,
}

pub fn iniciar(
    indice: usize,
    id: IdFuente,
    tx: Emisor,
    inicio: Instant,
    ancho: u32,
    alto: u32,
    fps: u32,
) -> io::Result<CamaraActiva> {
    let dev = Device::new(indice)?;
    let fmt = dev.set_format(&Format::new(ancho, alto, FourCC::new(b"NV12")))?;
    if fmt.fourcc.repr != *b"NV12" {
        return Err(io::Error::other(format!(
            "Se solicitó NV12, pero el dispositivo devolvió {:?}",
            String::from_utf8_lossy(&fmt.fourcc.repr)
        )));
    }
    dev.set_params(&Parameters::with_fps(fps))?;
    let ancho = fmt.width;
    let alto = fmt.height;
    let stride = fmt.stride;
    let formato = Formato::Nv12;
    let mut stream = Stream::with_buffers(
        &dev,
        Type::VideoCapture,
        4,
    )?;
    let parar = Arc::new(AtomicBool::new(false));
    let parar_hilo = parar.clone();
    let handle = thread::Builder::new()
        .name(format!("captura-camara-{indice}"))
        .spawn(move || {
            let mut secuencia = 0u64;
            loop {
                if parar_hilo.load(Ordering::Relaxed) || tx.is_closed() {
                    break;
                }
                let (buf, meta) = match stream.next() {
                    Ok(frame) => frame,
                    Err(e) => {
                        eprintln!("Cámara {indice}: error de captura: {e}");
                        break;
                    }
                };
                let bytes = meta.bytesused as usize;
                if bytes == 0 || bytes > buf.len() {
                    eprintln!(
                        "Cámara {indice}: tamaño de frame inválido ({bytes})"
                    );
                    continue;
                }
                let datos = buf[..bytes].to_vec();
                let muestra = Muestra {
                    fuente: id,
                    secuencia,
                    pts: inicio.elapsed(),
                    contenido: Contenido::Video {
                        datos,
                        ancho,
                        alto,
                        stride,
                        formato,
                    },
                };
                match tx.try_send(muestra) {
                    Ok(()) => {
                        secuencia += 1;
                    }
                    Err(_) => {
                        if tx.is_closed() {
                            break;
                        }
                        secuencia += 1;
                    }
                }
            }
        })?;
    Ok(CamaraActiva {
        parar,
        hilo: Some(handle),
    })
}

impl CamaraActiva {
    pub fn detener(mut self) {
        self.parar.store(true, Ordering::Relaxed);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

