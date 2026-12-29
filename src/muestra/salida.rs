use std::{
    sync::mpsc::Receiver,
    thread::{self, JoinHandle},
};

use crate::{
    codifica::Codec,
    envia::{Dato, Destino, Publicador},
};

pub struct SesionSalida {
    hilo: Option<JoinHandle<Result<(), String>>>,
}

impl SesionSalida {
    pub fn iniciar(
        ruta: &str,
        codec: Codec,
        ancho: u32,
        alto: u32,
        receptor: Receiver<Dato>,
    ) -> Result<Self, String> {
        let destino = Destino::desde(ruta);
        let mut publicador = Publicador::nuevo(&destino, codec, ancho, alto)?;

        let hilo = thread::Builder::new()
            .name("escritor".into())
            .spawn(move || -> Result<(), String> {
                for dato in receptor {
                    publicador.publicar(dato)?;
                }
                publicador.cerrar()
            })
            .map_err(|e| e.to_string())?;

        Ok(Self {
            hilo: Some(hilo),
        })
    }

    pub fn cerrar(mut self) -> Result<(), String> {
        let Some(hilo) = self.hilo.take() else {
            return Ok(());
        };
        hilo.join()
            .map_err(|_| "falló el hilo de escritura".to_string())?
    }
}
