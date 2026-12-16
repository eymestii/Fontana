use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoGrabar {
    Parado,
    Iniciando,
    Grabando,
    Parando,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionGrabar {
    Iniciar,
    Parar,
}

pub struct BotonGrabar {
    estado: EstadoGrabar,
}

impl BotonGrabar {
    pub fn nuevo() -> Self {
        Self {
            estado: EstadoGrabar::Parado,
        }
    }

    pub fn estado(&self) -> EstadoGrabar {
        self.estado
    }

    pub fn ocupado(&self) -> bool {
        !matches!(self.estado, EstadoGrabar::Parado)
    }

    pub fn etiqueta(&self) -> &'static str {
        match self.estado {
            EstadoGrabar::Parado => "Grabar",
            EstadoGrabar::Iniciando => "Iniciando…",
            EstadoGrabar::Grabando => "Parar",
            EstadoGrabar::Parando => "Parando…",
        }
    }

    pub fn cambiar(&mut self, estado: EstadoGrabar) {
        self.estado = estado;
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) -> Option<AccionGrabar> {
        let activo = matches!(
            self.estado,
            EstadoGrabar::Parado | EstadoGrabar::Grabando
        );
        let boton = egui::Button::new(self.etiqueta()).min_size(egui::vec2(
            ui.available_width(),
            ui.spacing().interact_size.y,
        ));

        if !ui.add_enabled(activo, boton).clicked() {
            return None;
        }

        Some(match self.estado {
            EstadoGrabar::Parado => AccionGrabar::Iniciar,
            EstadoGrabar::Grabando => AccionGrabar::Parar,
            _ => unreachable!(),
        })
    }
}
