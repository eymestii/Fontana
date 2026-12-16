use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Grabar,
    Transmitir,
}

pub struct SelectorModo {
    seleccion: Modo,
}

impl SelectorModo {
    pub fn nuevo(seleccion: Modo) -> Self {
        Self { seleccion }
    }

    pub fn seleccion(&self) -> Modo {
        self.seleccion
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.seleccion, Modo::Grabar, "Grabar");
            ui.selectable_value(&mut self.seleccion, Modo::Transmitir, "Transmitir");
        });
    }
}
