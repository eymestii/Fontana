use std::{
    sync::mpsc::{self, sync_channel, Receiver, Sender},
    time::{Duration, Instant},
};

use eframe::egui;

use crate::{
    codifica::{Codec, Configuracion},
    envia::{Dato, Destino},
};

use super::{
    AccionGrabar, AccionTransmision, BotonGrabar, BotonTransmitir, CampoRuta, CampoUrl,
    DispositivoVideo, EstadoGrabar, EstadoTransmision, Modo, SelectorAudio, SelectorModo,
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
        destino: Destino,
    ) -> Result<Self, String> {
        let inicio = Instant::now();
        let config = Configuracion::grabacion(Codec::Hevc, FPS);

        let (emisor, receptor) = sync_channel::<Dato>(512);

        let video =
            SesionVideo::iniciar(&dispositivo, emisor.clone(), config, inicio).await?;

        let salida = match SesionSalida::iniciar(
            &destino,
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
                destino.audio(),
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

    async fn transmitir(
        dispositivo: DispositivoVideo,
        microfono: Option<usize>,
        destino: Destino,
    ) -> Result<Self, String> {
        let inicio = Instant::now();
        let config = Configuracion::streaming(Codec::H264, FPS);

        let (emisor, receptor) = sync_channel::<Dato>(512);

        let salida = SesionSalida::iniciar(
            &destino,
            config.codec,
            ANCHO,
            ALTO,
            receptor,
        )?;

        let video = match SesionVideo::iniciar(
            &dispositivo,
            emisor.clone(),
            config,
            inicio,
        )
        .await
        {
            Ok(video) => video,
            Err(e) => {
                drop(emisor);
                let _ = salida.cerrar();
                return Err(e);
            }
        };

        let audio = match microfono {
            Some(indice) => match SesionAudio::iniciar(
                indice,
                destino.audio(),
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

enum Accion {
    IniciarGrabacion,
    PararGrabacion,
    IniciarTransmision,
    PararTransmision,
}

pub struct Vista {
    selector: SelectorVideo,
    selector_audio: SelectorAudio,
    selector_modo: SelectorModo,
    campo_ruta: CampoRuta,
    campo_url: CampoUrl,
    boton_grabar: BotonGrabar,
    boton_transmitir: BotonTransmitir,
    sesion: Option<SesionActiva>,
    rt: tokio::runtime::Runtime,
    eventos: Receiver<Evento>,
    eventos_tx: Sender<Evento>,
    mensaje: Option<String>,
}

impl Vista {
    pub fn nuevo(entrada: String) -> Self {
        let destino = Destino::desde(&entrada);
        let (modo, ruta, url) = match destino {
            Destino::Archivo(u) => (Modo::Grabar, u, String::new()),
            _ => (Modo::Transmitir, "grabacion.mkv".to_string(), entrada),
        };

        let (eventos_tx, eventos) = mpsc::channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("no se pudo crear el runtime de Tokio");

        Self {
            selector: SelectorVideo::nuevo(),
            selector_audio: SelectorAudio::nuevo(),
            selector_modo: SelectorModo::nuevo(modo),
            campo_ruta: CampoRuta::nuevo(ruta),
            campo_url: CampoUrl::nuevo(url),
            boton_grabar: BotonGrabar::nuevo(),
            boton_transmitir: BotonTransmitir::nuevo(),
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

        eframe::run_native(
            "Fontana",
            eframe::NativeOptions::default(),
            Box::new(move |_cc| Ok(Box::new(Self::nuevo(entrada)))),
        )
    }

    fn boton_actual_parado(&mut self) {
        match self.selector_modo.seleccion() {
            Modo::Grabar => self.boton_grabar.cambiar(EstadoGrabar::Parado),
            Modo::Transmitir => self.boton_transmitir.cambiar(EstadoTransmision::Parado),
        }
    }

    fn recibir_eventos(&mut self) {
        while let Ok(evento) = self.eventos.try_recv() {
            match evento {
                Evento::Iniciada(Ok(sesion)) => {
                    self.sesion = Some(sesion);
                    match self.selector_modo.seleccion() {
                        Modo::Grabar => {
                            self.boton_grabar.cambiar(EstadoGrabar::Grabando);
                        }
                        Modo::Transmitir => {
                            self.boton_transmitir
                                .cambiar(EstadoTransmision::Transmitiendo);
                        }
                    }
                    self.mensaje = None;
                }
                Evento::Iniciada(Err(e)) => {
                    self.boton_actual_parado();
                    self.mensaje = Some(e);
                }
                Evento::Parada(Ok(())) => {
                    self.boton_actual_parado();
                    self.mensaje = None;
                }
                Evento::Parada(Err(e)) => {
                    self.boton_actual_parado();
                    self.mensaje = Some(e);
                }
            }
        }
    }

    fn destino_actual(&self) -> Result<Destino, String> {
        match self.selector_modo.seleccion() {
            Modo::Grabar => {
                let ruta = self.campo_ruta.valor().trim();
                if ruta.is_empty() {
                    return Err("Indica el archivo de salida.".into());
                }
                Ok(Destino::Archivo(ruta.to_string()))
            }
            Modo::Transmitir => {
                let url = self.campo_url.valor().trim();
                if url.is_empty() {
                    return Err("Indica una URL srt:// o rtmp://.".into());
                }
                let destino = Destino::desde(url);
                if !destino.en_vivo() {
                    return Err("URL inválida: usa srt://, rtmp:// o rtmps://.".into());
                }
                Ok(destino)
            }
        }
    }

    fn iniciar_grabacion(
        &mut self,
        dispositivo: DispositivoVideo,
        microfono: Option<usize>,
        destino: Destino,
    ) {
        self.boton_grabar.cambiar(EstadoGrabar::Iniciando);
        self.mensaje = None;

        let tx = self.eventos_tx.clone();
        self.rt.spawn(async move {
            let resultado = SesionActiva::grabar(dispositivo, microfono, destino).await;
            let _ = tx.send(Evento::Iniciada(resultado));
        });
    }

    fn iniciar_transmision(
        &mut self,
        dispositivo: DispositivoVideo,
        microfono: Option<usize>,
        destino: Destino,
    ) {
        self.boton_transmitir
            .cambiar(EstadoTransmision::Iniciando);
        self.mensaje = None;

        let tx = self.eventos_tx.clone();
        self.rt.spawn(async move {
            let resultado =
                SesionActiva::transmitir(dispositivo, microfono, destino).await;
            let _ = tx.send(Evento::Iniciada(resultado));
        });
    }

    fn parar_sesion(&mut self) {
        let Some(sesion) = self.sesion.take() else {
            self.boton_actual_parado();
            return;
        };

        match self.selector_modo.seleccion() {
            Modo::Grabar => self.boton_grabar.cambiar(EstadoGrabar::Parando),
            Modo::Transmitir => {
                self.boton_transmitir.cambiar(EstadoTransmision::Parando);
            }
        }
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
        let ocupado = self.boton_grabar.ocupado() || self.boton_transmitir.ocupado();

        egui::Panel::top("controles").show(ui, |ui| {
            ui.spacing_mut().interact_size.y = ALTO_CONTROLES;

            let mut accion = None;

            ui.vertical(|ui| {
                ui.add_enabled_ui(!ocupado, |ui| {
                    self.selector.mostrar(ui);
                    self.selector_audio.mostrar(ui);
                    self.selector_modo.mostrar(ui);
                    match self.selector_modo.seleccion() {
                        Modo::Grabar => self.campo_ruta.mostrar(ui),
                        Modo::Transmitir => self.campo_url.mostrar(ui),
                    }
                });

                match self.selector_modo.seleccion() {
                    Modo::Grabar => {
                        if let Some(a) = self.boton_grabar.mostrar(ui) {
                            accion = Some(match a {
                                AccionGrabar::Iniciar => Accion::IniciarGrabacion,
                                AccionGrabar::Parar => Accion::PararGrabacion,
                            });
                        }
                    }
                    Modo::Transmitir => {
                        if let Some(a) = self.boton_transmitir.mostrar(ui) {
                            accion = Some(match a {
                                AccionTransmision::Iniciar => {
                                    Accion::IniciarTransmision
                                }
                                AccionTransmision::Parar => Accion::PararTransmision,
                            });
                        }
                    }
                }
            });

            if let Some(accion) = accion {
                match accion {
                    Accion::IniciarGrabacion | Accion::IniciarTransmision => {
                        let es_grabar =
                            matches!(accion, Accion::IniciarGrabacion);

                        if let Some(dispositivo) =
                            self.selector.seleccion().cloned()
                        {
                            let microfono =
                                self.selector_audio.indice_microfono();
                            match self.destino_actual() {
                                Ok(destino) => {
                                    if es_grabar {
                                        self.iniciar_grabacion(
                                            dispositivo,
                                            microfono,
                                            destino,
                                        );
                                    } else {
                                        self.iniciar_transmision(
                                            dispositivo,
                                            microfono,
                                            destino,
                                        );
                                    }
                                }
                                Err(e) => self.mensaje = Some(e),
                            }
                        } else {
                            self.mensaje =
                                Some("Selecciona una fuente de vídeo.".into());
                        }
                    }
                    Accion::PararGrabacion | Accion::PararTransmision => {
                        self.parar_sesion();
                    }
                }
            }

            if let Some(mensaje) = &self.mensaje {
                ui.colored_label(egui::Color32::LIGHT_RED, mensaje);
            }
        });

        if self.boton_grabar.ocupado() || self.boton_transmitir.ocupado() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
