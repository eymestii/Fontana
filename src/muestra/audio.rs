use std::{
    sync::mpsc::SyncSender,
    thread::{self, JoinHandle},
    time::Instant,
};

use cpal::traits::{DeviceTrait, HostTrait};
use eframe::egui;

use crate::{
    codifica::{CodificaAudio, CodificadorAac, CodificadorAudio},
    envia::{CodecAudio, Dato},
    fuente::{self, Contenido, Muestra},
    normaliza,
};

use super::tipos::DispositivoAudio;

const ID_AUDIO: u32 = 10;

pub struct SelectorAudio {
    opciones: Vec<DispositivoAudio>,
    seleccion: Option<usize>,
}

impl SelectorAudio {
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
        let host = cpal::default_host();
        let predeterminado = host.default_input_device().map(|d| d.to_string());
        let Ok(dispositivos) = host.input_devices() else {
            return;
        };

        for (indice, dispositivo) in dispositivos.enumerate() {
            let nombre = dispositivo.to_string();
            self.opciones.push(DispositivoAudio::Microfono { indice, nombre });
        }

        if self.seleccion.map_or(true, |i| i >= self.opciones.len()) {
            self.seleccion = predeterminado
                .and_then(|buscado| {
                    self.opciones.iter().position(|d| match d {
                        DispositivoAudio::Microfono { nombre, .. } => *nombre == buscado,
                    })
                })
                .or(if self.opciones.is_empty() { None } else { Some(0) });
        }
    }

    pub fn seleccion(&self) -> Option<&DispositivoAudio> {
        self.seleccion.and_then(|i| self.opciones.get(i))
    }

    pub fn indice_microfono(&self) -> Option<usize> {
        match self.seleccion() {
            Some(DispositivoAudio::Microfono { indice, .. }) => Some(*indice),
            None => None,
        }
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        let texto = self
            .seleccion()
            .map(DispositivoAudio::etiqueta)
            .unwrap_or_else(|| "Sin micrófono".into());

        egui::ComboBox::from_id_salt("selector_audio")
            .width(ui.available_width())
            .selected_text(texto)
            .show_ui(ui, |ui| {
                for (i, dispositivo) in self.opciones.iter().enumerate() {
                    if ui
                        .selectable_label(self.seleccion == Some(i), dispositivo.etiqueta())
                        .clicked()
                    {
                        self.seleccion = Some(i);
                    }
                }
            });
    }
}

pub struct SesionAudio {
    flujo: Option<cpal::Stream>,
    hilo: Option<JoinHandle<()>>,
}

impl SesionAudio {
    pub fn iniciar(
        indice: usize,
        codec: CodecAudio,
        emisor: SyncSender<Dato>,
        inicio: Instant,
    ) -> Result<Self, String> {
        let mut codificador: Box<dyn CodificaAudio + Send> = match codec {
            CodecAudio::Opus => Box::new(CodificadorAudio::nuevo(128_000)?),
            CodecAudio::Aac => Box::new(CodificadorAac::nuevo(128_000)?),
        };

        let (tx, rx) = tokio::sync::mpsc::channel::<Muestra>(64);

        let hilo = thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let mut rx = rx;
                while let Some(m) = rx.blocking_recv() {
                    if !matches!(&m.contenido, Contenido::Audio { .. }) {
                        continue;
                    }
                    let Some(f) = normaliza::audio::procesar(m) else {
                        continue;
                    };
                    match codificador.codificar(&f) {
                        Ok(paquetes) => {
                            for paquete in paquetes {
                                if emisor.send(Dato::Audio(paquete)).is_err() {
                                    return;
                                }
                            }
                        }
                        Err(e) => eprintln!("audio: {e}"),
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        let flujo = match fuente::audio::iniciar(indice, ID_AUDIO, tx, inicio) {
            Ok(flujo) => flujo,
            Err(e) => {
                let _ = hilo.join();
                return Err(format!("audio: {e}"));
            }
        };

        Ok(Self {
            flujo: Some(flujo),
            hilo: Some(hilo),
        })
    }

    pub fn detener(mut self) -> Result<(), String> {
        drop(self.flujo.take());
        if let Some(hilo) = self.hilo.take() {
            hilo.join()
                .map_err(|_| "falló el hilo de audio".to_string())?;
        }
        Ok(())
    }
}
