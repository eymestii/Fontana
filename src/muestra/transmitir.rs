use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoTransmision {
    Parado,
    Iniciando,
    Transmitiendo,
    Parando,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionTransmision {
    Iniciar,
    Parar,
}

pub struct BotonTransmitir {
    estado: EstadoTransmision,
}

impl BotonTransmitir {
    pub fn nuevo() -> Self {
        Self {
            estado: EstadoTransmision::Parado,
        }
    }

    pub fn estado(&self) -> EstadoTransmision {
        self.estado
    }

    pub fn ocupado(&self) -> bool {
        !matches!(self.estado, EstadoTransmision::Parado)
    }

    pub fn etiqueta(&self) -> &'static str {
        match self.estado {
            EstadoTransmision::Parado => "Transmitir",
            EstadoTransmision::Iniciando => "Iniciando…",
            EstadoTransmision::Transmitiendo => "Detener",
            EstadoTransmision::Parando => "Parando…",
        }
    }

    pub fn cambiar(&mut self, estado: EstadoTransmision) {
        self.estado = estado;
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) -> Option<AccionTransmision> {
        let activo = matches!(
            self.estado,
            EstadoTransmision::Parado | EstadoTransmision::Transmitiendo
        );
        let boton = egui::Button::new(self.etiqueta()).min_size(egui::vec2(
            ui.available_width(),
            ui.spacing().interact_size.y,
        ));

        if !ui.add_enabled(activo, boton).clicked() {
            return None;
        }

        Some(match self.estado {
            EstadoTransmision::Parado => AccionTransmision::Iniciar,
            EstadoTransmision::Transmitiendo => AccionTransmision::Parar,
            _ => unreachable!(),
        })
    }
}
