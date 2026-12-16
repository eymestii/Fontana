use std::fs;
use eframe::egui;
use v4l::{capability::Flags, Device};
use super::tipos::DispositivoVideo;
use std::{
    sync::mpsc::SyncSender,
    thread::{self, JoinHandle},
    time::Instant,
};

use crate::{
    codifica::{Codificador, Configuracion},
    envia::Dato,
    fuente::{self, Muestra},
    normaliza,
};

pub struct SelectorVideo {
    opciones: Vec<DispositivoVideo>,
    seleccion: Option<usize>,
}

impl SelectorVideo {
    pub fn nuevo() -> Self {
        let mut selector = Self {
            opciones: Vec::new(),
            seleccion: None,
        };
        selector.refrescar();
        selector
    }
    pub fn refrescar(&mut self) {
        self.opciones.clear();
        for entrada in fs::read_dir("/dev").into_iter().flatten().flatten() {
            let nombre = entrada.file_name();
            let Some(texto) = nombre.to_str() else { continue };
            let Some(resto) = texto.strip_prefix("video") else { continue };
            let Ok(indice) = resto.parse::<usize>() else { continue };
            let Ok(dev) = Device::new(indice) else { continue };
            let Ok(caps) = dev.query_caps() else { continue };
            if !caps.capabilities.contains(Flags::VIDEO_CAPTURE) {
                continue;
            }
            self.opciones.push(DispositivoVideo::Camara {
                indice,
                nombre: caps.card,
            });
        }
        self.opciones.push(DispositivoVideo::Pantalla);
        if self.seleccion.map_or(true, |i| i >= self.opciones.len()) {
            self.seleccion = if self.opciones.is_empty() { None } else { Some(0) };
        }
    }
    pub fn seleccion(&self) -> Option<&DispositivoVideo> {
        self.seleccion.and_then(|i| self.opciones.get(i))
    }
    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        let texto = self
            .seleccion()
            .map(DispositivoVideo::etiqueta)
            .unwrap_or_else(|| "Selecciona vídeo".into());

        egui::ComboBox::from_id_salt("selector_video")
            .width(ui.available_width())
            .selected_text(texto)
            .show_ui(ui, |ui| {
                for (i, dispositivo) in self.opciones.iter().enumerate() {
                    if ui
                        .selectable_label(
                            self.seleccion == Some(i),
                            dispositivo.etiqueta(),
                        )
                        .clicked()
                    {
                        self.seleccion = Some(i);
                    }
                }
            });
    }
}

const ID_VIDEO: u32 = 0;
const ANCHO: u32 = 1920;
const ALTO: u32 = 1080;

enum FuenteActiva {
    Camara(fuente::cam::CamaraActiva),
    Pantalla(fuente::screen::PantallaActiva),
}

impl FuenteActiva {
    fn detener(self) {
        match self {
            Self::Camara(c) => c.detener(),
            Self::Pantalla(p) => p.detener(),
        }
    }
}

pub struct SesionVideo {
    fuente: Option<FuenteActiva>,
    video: Option<JoinHandle<()>>,
}

impl SesionVideo {
    pub async fn iniciar(
        dispositivo: &DispositivoVideo,
        emisor: SyncSender<Dato>,
        config: Configuracion,
        inicio: Instant,
    ) -> Result<Self, String> {
        let pantalla = match dispositivo {
            DispositivoVideo::Pantalla => Some(
                fuente::screen::seleccionar()
                    .await
                    .map_err(|e| e.to_string())?,
            ),
            _ => None,
        };

        let (tx, rx) = tokio::sync::mpsc::channel::<Muestra>(4);

        let video = thread::Builder::new()
            .name("video".into())
            .spawn(move || {
                let mut rx = rx;
                let mut codificador = match Codificador::nuevo(ANCHO, ALTO, config) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("video: {e}");
                        return;
                    }
                };

                while let Some(mut m) = rx.blocking_recv() {
                    while let Ok(nueva) = rx.try_recv() {
                        m = nueva;
                    }
                    let Some(f) = normaliza::video::procesar(m) else {
                        continue;
                    };
                    match codificador.codificar(&f) {
                        Ok(paquete) => {
                            if emisor.send(Dato::Video(paquete)).is_err() {
                                break;
                            }
                        }
                        Err(e) => eprintln!("video: {e}"),
                    }
                }

                match codificador.terminar() {
                    Ok(paquetes) => {
                        for paquete in paquetes {
                            if emisor.send(Dato::Video(paquete)).is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => eprintln!("video: {e}"),
                }
            })
            .map_err(|e| e.to_string())?;

        let fuente = match dispositivo {
            DispositivoVideo::Camara { indice, .. } => {
                match fuente::cam::iniciar(
                    *indice,
                    ID_VIDEO,
                    tx.clone(),
                    inicio,
                    ANCHO,
                    ALTO,
                    config.fps,
                ) {
                    Ok(c) => FuenteActiva::Camara(c),
                    Err(e) => {
                        drop(tx);
                        let _ = video.join();
                        return Err(e.to_string());
                    }
                }
            }
            DispositivoVideo::Pantalla => {
                let sesion = pantalla.ok_or("sin sesión de pantalla")?;
                match fuente::screen::iniciar(sesion, tx.clone(), inicio, ID_VIDEO) {
                    Ok(p) => FuenteActiva::Pantalla(p),
                    Err(e) => {
                        drop(tx);
                        let _ = video.join();
                        return Err(e.to_string());
                    }
                }
            }
        };

        drop(tx);

        Ok(Self {
            fuente: Some(fuente),
            video: Some(video),
        })
    }

    pub fn detener(mut self) -> Result<(), String> {
        if let Some(fuente) = self.fuente.take() {
            fuente.detener();
        }
        if let Some(video) = self.video.take() {
            video
                .join()
                .map_err(|_| "falló el hilo de vídeo".to_string())?;
        }
        Ok(())
    }
}
