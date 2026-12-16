use eframe::egui;

pub struct CampoUrl {
    texto: String,
}

impl CampoUrl {
    pub fn nuevo(texto: impl Into<String>) -> Self {
        Self {
            texto: texto.into(),
        }
    }

    pub fn valor(&self) -> &str {
        &self.texto
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.texto)
                .hint_text("url")
                .desired_width(ui.available_width()),
        );
    }
}
