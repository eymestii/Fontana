#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispositivoVideo {
    Camara { indice: usize, nombre: String },
    Pantalla,
}

impl DispositivoVideo {
    pub fn etiqueta(&self) -> String {
        match self {
            Self::Camara { indice, nombre } => format!("{nombre} (/dev/video{indice})"),
            Self::Pantalla => "Pantalla".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispositivoAudio {
    Microfono { indice: usize, nombre: String },
}

impl DispositivoAudio {
    pub fn etiqueta(&self) -> String {
        match self {
            Self::Microfono { nombre, .. } => nombre.clone(),
        }
    }
}
