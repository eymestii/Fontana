use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

use eframe::egui;

pub struct CampoRuta {
    texto: String,
    pendiente: Option<Receiver<Option<PathBuf>>>,
}

impl CampoRuta {
    pub fn nuevo(texto: impl Into<String>) -> Self {
        Self {
            texto: texto.into(),
            pendiente: None,
        }
    }

    pub fn valor(&self) -> &str {
        &self.texto
    }

    fn recoger_resultado(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.pendiente.take() else {
            return;
        };

        match rx.try_recv() {
            Ok(Some(mut ruta)) => {
                if ruta.extension().is_none() {
                    ruta.set_extension("mkv");
                }
                self.texto = ruta.display().to_string();
            }
            Ok(None) => {
                // El usuario canceló el diálogo.
            }
            Err(TryRecvError::Empty) => {
                self.pendiente = Some(rx);
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                // El hilo del diálogo terminó sin devolver nada.
            }
        }
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        self.recoger_resultado(ui.ctx());
        let abriendo = self.pendiente.is_some();
        ui.horizontal(|ui| {
            let ancho_edicion = (ui.available_width() - 90.0).max(120.0);
            ui.add_enabled_ui(!abriendo, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.texto)
                        .hint_text("grabacion.mkv")
                        .desired_width(ancho_edicion),
                );
            });

            let etiqueta = if abriendo { "Abriendo…" } else { "Examinar…" };
            if ui
                .add_enabled(!abriendo, egui::Button::new(etiqueta))
                .clicked()
            {
                let actual = std::path::Path::new(&self.texto).to_path_buf();
                let (tx, rx) = mpsc::channel();
                self.pendiente = Some(rx);

                thread::spawn(move || {
                    let mut dialogo = rfd::FileDialog::new()
                        .add_filter("Matroska", &["mkv"])
                        .set_file_name(
                            actual
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("grabacion.mkv"),
                        );

                    if let Some(dir) = actual.parent() {
                        if !dir.as_os_str().is_empty() && dir.exists() {
                            dialogo = dialogo.set_directory(dir);
                        }
                    }

                    let _ = tx.send(dialogo.save_file());
                });
            }
        });
    }
}
