use std::{
    sync::mpsc::{self, sync_channel, Receiver, Sender},
    time::{Duration, Instant},
};

use eframe::egui;

use crate::{
    codifica::{Codec, Configuracion},
    envia::Dato,
};

use super::{
    AccionGrabar, BotonGrabar, CampoRuta, DispositivoVideo, EstadoGrabar, SelectorAudio,
    SelectorVideo, SesionAudio, SesionSalida, SesionVideo,
};

const ANCHO: u32 = 1920;
const ALTO: u32 = 1080;
const FPS: u32 = 30;
const ALTO_CONTROLES: f32 = 34.0;

struct SesionActiva {
    video: SesionVideo,
    audio: Option<SesionAudio>,
    salida: SesionSalida,
}

impl SesionActiva {
    async fn grabar(
        dispositivo: DispositivoVideo,
        microfono: Option<usize>,
        ruta: String,
    ) -> Result<Self, String> {
        let inicio = Instant::now();
        let config = Configuracion::grabacion(Codec::Hevc, FPS);

        let (emisor, receptor) = sync_channel::<Dato>(512);

        let video =
            SesionVideo::iniciar(&dispositivo, emisor.clone(), config, inicio).await?;

        let salida = match SesionSalida::iniciar(
            &ruta,
            config.codec,
            ANCHO,
            ALTO,
            receptor,
        ) {
            Ok(salida) => salida,
            Err(e) => {
                drop(emisor);
                let _ = video.detener();
                return Err(e);
            }
        };

        let audio = match microfono {
            Some(indice) => match SesionAudio::iniciar(
                indice,
                emisor.clone(),
                inicio,
            ) {
                Ok(audio) => Some(audio),
                Err(e) => {
                    drop(emisor);
                    let _ = video.detener();
                    let _ = salida.cerrar();
                    return Err(e);
                }
            },
            None => None,
        };

        drop(emisor);
        Ok(Self {
            video,
            audio,
            salida,
        })
    }

    fn detener(mut self) -> Result<(), String> {
        let mut errores = Vec::new();

        if let Some(audio) = self.audio.take() {
            if let Err(e) = audio.detener() {
                errores.push(e);
            }
        }
        if let Err(e) = self.video.detener() {
            errores.push(e);
        }
        if let Err(e) = self.salida.cerrar() {
            errores.push(e);
        }

        if errores.is_empty() {
            Ok(())
        } else {
            Err(errores.join("; "))
        }
    }
}

enum Evento {
    Iniciada(Result<SesionActiva, String>),
    Parada(Result<(), String>),
}

pub struct Vista {
    selector: SelectorVideo,
    selector_audio: SelectorAudio,
    campo_ruta: CampoRuta,
    boton_grabar: BotonGrabar,
    sesion: Option<SesionActiva>,
    rt: tokio::runtime::Runtime,
    eventos: Receiver<Evento>,
    eventos_tx: Sender<Evento>,
    mensaje: Option<String>,
}

impl Vista {
    pub fn nuevo(entrada: String) -> Self {
        let (eventos_tx, eventos) = mpsc::channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("no se pudo crear el runtime de Tokio");

        Self {
            selector: SelectorVideo::nuevo(),
            selector_audio: SelectorAudio::nuevo(),
            campo_ruta: CampoRuta::nuevo(entrada),
            boton_grabar: BotonGrabar::nuevo(),
            sesion: None,
            rt,
            eventos,
            eventos_tx,
            mensaje: None,
        }
    }

    pub fn iniciar() -> eframe::Result<()> {
        let entrada = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "grabacion.mkv".into());

        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_decorations(false)      // quita barra de título y bordes
                .with_always_on_top()          // permanece encima de otras ventanas
                .with_transparent(true)        // fondo transparente (si el compositor lo soporta)
                .with_resizable(false)         // tamaño fijo
                .with_inner_size(egui::vec2(320.0, 200.0)), // ventana pequeña
            ..Default::default()
        };

        eframe::run_native(
            "Fontana",
            options,
            Box::new(move |_cc| Ok(Box::new(Self::nuevo(entrada)))),
        )
    }

    fn recibir_eventos(&mut self) {
        while let Ok(evento) = self.eventos.try_recv() {
            match evento {
                Evento::Iniciada(Ok(sesion)) => {
                    self.sesion = Some(sesion);
                    self.boton_grabar.cambiar(EstadoGrabar::Grabando);
                    self.mensaje = None;
                }
                Evento::Iniciada(Err(e)) | Evento::Parada(Err(e)) => {
                    self.boton_grabar.cambiar(EstadoGrabar::Parado);
                    self.mensaje = Some(e);
                }
                Evento::Parada(Ok(())) => {
                    self.boton_grabar.cambiar(EstadoGrabar::Parado);
                    self.mensaje = None;
                }
            }
        }
    }

    fn iniciar_grabacion(&mut self) {
        let Some(dispositivo) = self.selector.seleccion().cloned() else {
            self.mensaje = Some("Selecciona una fuente de vídeo.".into());
            return;
        };
        let ruta = self.campo_ruta.valor().trim().to_string();
        if ruta.is_empty() {
            self.mensaje = Some("Indica el archivo de salida.".into());
            return;
        }
        let microfono = self.selector_audio.indice_microfono();

        self.boton_grabar.cambiar(EstadoGrabar::Iniciando);
        self.mensaje = None;

        let tx = self.eventos_tx.clone();
        self.rt.spawn(async move {
            let resultado = SesionActiva::grabar(dispositivo, microfono, ruta).await;
            let _ = tx.send(Evento::Iniciada(resultado));
        });
    }

    fn parar_sesion(&mut self) {
        let Some(sesion) = self.sesion.take() else {
            self.boton_grabar.cambiar(EstadoGrabar::Parado);
            return;
        };

        self.boton_grabar.cambiar(EstadoGrabar::Parando);
        self.mensaje = None;

        let tx = self.eventos_tx.clone();
        self.rt.spawn(async move {
            let resultado = tokio::task::spawn_blocking(move || sesion.detener())
                .await
                .unwrap_or_else(|e| Err(format!("detener: {e}")));
            let _ = tx.send(Evento::Parada(resultado));
        });
    }
}

impl eframe::App for Vista {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.recibir_eventos();
        let ctx = ui.ctx().clone();
        let ocupado = self.boton_grabar.ocupado();

        egui::Panel::top("controles").show(ui, |ui| {
            ui.spacing_mut().interact_size.y = ALTO_CONTROLES;

            let mut accion = None;

            ui.vertical(|ui| {
                ui.add_enabled_ui(!ocupado, |ui| {
                    self.selector.mostrar(ui);
                    self.selector_audio.mostrar(ui);
                    self.campo_ruta.mostrar(ui);
                });

                accion = self.boton_grabar.mostrar(ui);
            });

            match accion {
                Some(AccionGrabar::Iniciar) => self.iniciar_grabacion(),
                Some(AccionGrabar::Parar) => self.parar_sesion(),
                None => {}
            }

            if let Some(mensaje) = &self.mensaje {
                ui.colored_label(egui::Color32::LIGHT_RED, mensaje);
            }
        });

        if self.boton_grabar.ocupado() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
