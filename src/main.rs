mod codifica;
mod envia;
mod fuente;
mod normaliza;
mod muestra;

fn main() -> eframe::Result<()> {
    muestra::Vista::iniciar()
}
