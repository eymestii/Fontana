use std::{
    error::Error,
    io,
    os::fd::OwnedFd,
    thread,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use ashpd::desktop::{
    Session,
    screencast::{
        CursorMode,
        Screencast,
        SelectSourcesOptions,
        SourceType,
    },
};
use pipewire as pw;
use pw::{
    properties::properties,
    spa,
};

use super::{
    Contenido,
    Emisor,
    Formato,
    IdFuente,
    Muestra,
};

pub struct PantallaSeleccionada {
    pub nodo: u32,
}

pub struct Sesion {
    pub pantallas: Vec<PantallaSeleccionada>,
    pub fd: OwnedFd,
    pub portal: Session<Screencast>,
}

pub struct PantallaActiva {
    parar: Arc<AtomicBool>,
    hilo: Option<thread::JoinHandle<()>>,
}

struct Datos {
    formato: spa::param::video::VideoInfoRaw,
    tx: Emisor,
    id: IdFuente,
    secuencia: u64,
    inicio: Instant,
}

impl PantallaActiva {
    pub fn detener(mut self) {
        self.parar.store(true, Ordering::Relaxed);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

pub async fn seleccionar() -> ashpd::Result<Sesion> {
    let portal = Screencast::new().await?;
    let sesion = portal
        .create_session(Default::default())
        .await?;
    portal
        .select_sources(
            &sesion,
            SelectSourcesOptions::default()
                .set_cursor_mode(CursorMode::HIDDEN)
                .set_sources(
                    SourceType::MONITOR
                        | SourceType::WINDOW,
                )
                .set_multiple(false),
        )
        .await?;
    let respuesta = portal
        .start(&sesion, None, Default::default())
        .await?
        .response()?;
    let pantallas = respuesta
        .streams()
        .iter()
        .map(|s| PantallaSeleccionada {
            nodo: s.pipe_wire_node_id(),
        })
        .collect();
    let fd = portal
        .open_pipe_wire_remote(&sesion, Default::default())
        .await?;
    Ok(Sesion {
        pantallas,
        fd,
        portal: sesion,
    })
}

pub fn iniciar(
    sesion: Sesion,
    tx: Emisor,
    inicio: Instant,
    id: IdFuente,
) -> io::Result<PantallaActiva> {
    let Sesion {
        pantallas,
        fd,
        portal,
    } = sesion;

    let parar = Arc::new(AtomicBool::new(false));
    let parar_hilo = parar.clone();

    let hilo = thread::Builder::new()
        .name("captura-pantalla".into())
        .spawn(move || {
            if let Err(e) = capturar(pantallas, fd, portal, tx, inicio, id, parar_hilo) {
                eprintln!("pantalla: {e}");
            }
        })?;

    Ok(PantallaActiva {
        parar,
        hilo: Some(hilo),
    })
}


fn capturar(
    pantallas: Vec<PantallaSeleccionada>,
    fd: OwnedFd,
    portal: Session<Screencast>,
    tx: Emisor,
    inicio: Instant,
    id: IdFuente,
    parar: Arc<AtomicBool>,
) -> Result<(), Box<dyn Error>> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let _portal = portal;
    let contexto = pw::context::ContextBox::new(mainloop.loop_(), None)?;
    let core = contexto.connect_fd(fd, None)?;
    let values = pw::spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &pw::spa::pod::Value::Object(
            pw::spa::pod::object!(
                pw::spa::utils::SpaTypes::ObjectParamFormat,
                spa::param::ParamType::EnumFormat,
                pw::spa::pod::property!(
                    spa::param::format::FormatProperties::MediaType,
                    Id,
                    spa::param::format::MediaType::Video
                ),
                pw::spa::pod::property!(
                    spa::param::format::FormatProperties::MediaSubtype,
                    Id,
                    spa::param::format::MediaSubtype::Raw
                ),
                pw::spa::pod::property!(
                    spa::param::format::FormatProperties::VideoFormat,
                    Id,
                    spa::param::video::VideoFormat::BGRx
                ),
                pw::spa::pod::property!(
                    spa::param::format::FormatProperties::VideoSize,
                    Choice,
                    Range,
                    Rectangle,
                    pw::spa::utils::Rectangle {
                        width: 1920,
                        height: 1080
                    },
                    pw::spa::utils::Rectangle {
                        width: 1920,
                        height: 1080
                    },
                    pw::spa::utils::Rectangle {
                        width: 1920,
                        height: 1080
                    }
                ),
                pw::spa::pod::property!(
                    spa::param::format::FormatProperties::VideoFramerate,
                    Choice,
                    Range,
                    Fraction,
                    pw::spa::utils::Fraction {
                        num: 30,
                        denom: 1
                    },
                    pw::spa::utils::Fraction {
                        num: 0,
                        denom: 1
                    },
                    pw::spa::utils::Fraction {
                        num: 240,
                        denom: 1
                    }
                ),
            ),
        ),
    )?
    .0
    .into_inner();

    let mut vivos = Vec::new();
    for pantalla in pantallas {
        let stream = pw::stream::StreamBox::new(
            &core,
            "fontana-pantalla",
            properties! {
                *pw::keys::MEDIA_TYPE => "Video",
                *pw::keys::MEDIA_CATEGORY => "Capture",
                *pw::keys::MEDIA_ROLE => "Screen",
            },
        )?;
        let datos = Datos {
            formato: Default::default(),
            tx: tx.clone(),
            id,
            secuencia: 0,
            inicio,
        };
        let listener = stream
            .add_local_listener_with_user_data(datos)
            .param_changed(|_, d, clave, param| {
                let Some(param) = param else {
                    return;
                };
                if clave != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                if let Ok((
                    spa::param::format::MediaType::Video,
                    spa::param::format::MediaSubtype::Raw,
                )) = spa::param::format_utils::parse_format(param)
                {
                    let _ = d.formato.parse(param);
                }
            })
            .process(|stream, d| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let Some(data) = buffer.datas_mut().first_mut() else {
                    return;
                };
                let (offset, size, stride) = {
                    let c = data.chunk();
                    (c.offset() as usize, c.size() as usize, c.stride())
                };
                let Some(bytes) = data.data() else {
                    return;
                };
                let fin = offset + size;
                if size == 0 || fin > bytes.len() {
                    return;
                }
                let tam = d.formato.size();
                let (ancho, alto) = (tam.width, tam.height);
                if ancho == 0 || alto == 0 {
                    return;
                }
                let muestra = Muestra {
                    fuente: d.id,
                    secuencia: d.secuencia,
                    pts: d.inicio.elapsed(),
                    contenido: Contenido::Video {
                        datos: bytes[offset..fin].to_vec(),
                        ancho,
                        alto,
                        stride: if stride > 0 {
                            stride as u32
                        } else {
                            ancho * 4
                        },
                        formato: Formato::Bgrx,
                    },
                };
                let _ = d.tx.try_send(muestra);
                d.secuencia += 1;
            })
            .register()?;

        let pod = spa::pod::Pod::from_bytes(&values).unwrap();
        let mut params = [pod];
        stream.connect(
            spa::utils::Direction::Input,
            Some(pantalla.nodo),
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )?;
        vivos.push((stream, listener));
    }
    while !parar.load(Ordering::Relaxed) {
        mainloop.loop_().iterate(Duration::from_millis(10));
    }
    drop(vivos);
    Ok(())
}
