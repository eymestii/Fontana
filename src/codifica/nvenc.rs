use std::{ffi::c_void, mem, ptr};
use libloading::Library;

use super::{
    config,
    cuda::Cuda,
    enlace::*,
    tipos::{Configuracion, Paquete, Resultado},
};

use crate::normaliza::tipos::FrameVideo;

pub struct Codificador {
    _lib: Library,
    fl: NV_ENCODE_API_FUNCTION_LIST,
    enc: *mut c_void,
    _cuda: Cuda,
    entrada: NV_ENC_INPUT_PTR,
    salida: NV_ENC_OUTPUT_PTR,
    ancho: u32,
    alto: u32,
    indice: u32,
    ultimo_pts: std::time::Duration,
    pic: NV_ENC_PIC_PARAMS,
    lock: NV_ENC_LOCK_BITSTREAM,
}

unsafe impl Send for Codificador {}

impl Codificador {
    pub fn nuevo(ancho: u32, alto: u32, cfg: Configuracion) -> Resultado<Self> {
        unsafe { Self::abrir(ancho, alto, cfg) }
    }

    unsafe fn abrir(ancho: u32, alto: u32, cfg: Configuracion) -> Resultado<Self> {
        if ancho == 0 || alto == 0 || ancho % 2 == 1 || alto % 2 == 1 {
            return Err(format!("dimensiones NV12 invalidas: {ancho}x{alto}"));
        }

        let cuda = Cuda::nuevo()?;
        let lib = Library::new("libnvidia-encode.so.1")
            .map_err(|e| format!("libnvidia-encode.so.1: {e}"))?;
        let crear: libloading::Symbol<unsafe extern "C" fn(*mut NV_ENCODE_API_FUNCTION_LIST) -> u32> =
            lib.get(b"NvEncodeAPICreateInstance\0")
                .map_err(|e| e.to_string())?;

        let mut fl: NV_ENCODE_API_FUNCTION_LIST = mem::zeroed();
        fl.version = v(2);
        revisar(crear(&mut fl), "NvEncodeAPICreateInstance")?;

        let mut sesion: NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS = mem::zeroed();
        sesion.version = v(1);
        sesion.deviceType = CUDA;
        sesion.device = cuda.ctx;
        sesion.apiVersion = API;
        let mut enc: *mut c_void = ptr::null_mut();
        revisar(
            api!(fl, nvEncOpenEncodeSessionEx)(&mut sesion, &mut enc),
            "nvEncOpenEncodeSessionEx",
        )?;

        let mut plantilla = config::construir(&fl, enc, &cfg)?;

        let mut ini: NV_ENC_INITIALIZE_PARAMS = mem::zeroed();
        ini.version = v_bit(7);
        ini.encodeGUID = cfg.codec.guid();
        ini.presetGUID = cfg.preset.guid();
        ini.encodeWidth = ancho;
        ini.encodeHeight = alto;
        ini.darWidth = ancho;
        ini.darHeight = alto;
        ini.frameRateNum = cfg.fps.max(1);
        ini.frameRateDen = 1;
        ini.enablePTD = 1;
        ini.tuningInfo = plantilla.tuning;
        ini.bufferFormat = NV12;
        ini.encodeConfig = &mut plantilla.config;
        revisar(
            api!(fl, nvEncInitializeEncoder)(enc, &mut ini),
            "nvEncInitializeEncoder",
        )?;

        let mut ci: NV_ENC_CREATE_INPUT_BUFFER = mem::zeroed();
        ci.version = v(2);
        ci.width = ancho;
        ci.height = alto;
        ci.bufferFmt = NV12;
        revisar(
            api!(fl, nvEncCreateInputBuffer)(enc, &mut ci),
            "nvEncCreateInputBuffer",
        )?;

        let mut cb: NV_ENC_CREATE_BITSTREAM_BUFFER = mem::zeroed();
        cb.version = v(1);
        revisar(
            api!(fl, nvEncCreateBitstreamBuffer)(enc, &mut cb),
            "nvEncCreateBitstreamBuffer",
        )?;

        let mut pic: NV_ENC_PIC_PARAMS = mem::zeroed();
        pic.version = v_bit(7);
        pic.inputWidth = ancho;
        pic.inputHeight = alto;
        pic.inputPitch = ancho;
        pic.inputBuffer = ci.inputBuffer;
        pic.outputBitstream = cb.bitstreamBuffer;
        pic.bufferFmt = NV12;
        pic.pictureStruct = _NV_ENC_PIC_STRUCT_NV_ENC_PIC_STRUCT_FRAME;

        let mut lock: NV_ENC_LOCK_BITSTREAM = mem::zeroed();
        lock.version = v_bit(2);
        lock.outputBitstream = cb.bitstreamBuffer;

        Ok(Self {
            _lib: lib,
            fl,
            enc,
            _cuda: cuda,
            entrada: ci.inputBuffer,
            salida: cb.bitstreamBuffer,
            ancho,
            alto,
            indice: 0,
            ultimo_pts: std::time::Duration::ZERO,
            pic,
            lock,
        })
    }

    /// Codifica un frame NV12 y devuelve su paquete Annex B.
    pub fn codificar(&mut self, frame: &FrameVideo) -> Resultado<Paquete> {
        if frame.ancho != self.ancho || frame.alto != self.alto {
            return Err(format!(
                "frame {}x{} != codificador {}x{}",
                frame.ancho, frame.alto, self.ancho, self.alto
            ));
        }
        if frame.stride < frame.ancho {
            return Err(format!("stride {} < ancho {}", frame.stride, frame.ancho));
        }
        let minimo = frame.stride as usize * self.alto as usize * 3 / 2;
        if frame.datos.len() < minimo {
            return Err(format!(
                "NV12 incompleto: {} < {}",
                frame.datos.len(),
                minimo
            ));
        }

        unsafe {
            let mut li: NV_ENC_LOCK_INPUT_BUFFER = mem::zeroed();
            li.version = v(1);
            li.inputBuffer = self.entrada;
            revisar(
                api!(self.fl, nvEncLockInputBuffer)(self.enc, &mut li),
                "nvEncLockInputBuffer",
            )?;
            super::nv12::subir(
                frame,
                li.bufferDataPtr as *mut u8,
                li.pitch as usize,
                self.ancho as usize,
                self.alto as usize,
            );
            revisar(
                api!(self.fl, nvEncUnlockInputBuffer)(self.enc, self.entrada),
                "nvEncUnlockInputBuffer",
            )?;

            self.pic.inputPitch = li.pitch;
            self.pic.frameIdx = self.indice;
            self.pic.inputTimeStamp = self.indice as u64;
            self.pic.encodePicFlags = 0;
            revisar(
                api!(self.fl, nvEncEncodePicture)(self.enc, &mut self.pic),
                "nvEncEncodePicture",
            )?;
            revisar(
                api!(self.fl, nvEncLockBitstream)(self.enc, &mut self.lock),
                "nvEncLockBitstream",
            )?;

            let bytes = std::slice::from_raw_parts(
                self.lock.bitstreamBufferPtr as *const u8,
                self.lock.bitstreamSizeInBytes as usize,
            );
            let datos = bytes.to_vec();
            let clave = matches!(self.lock.pictureType, TIPO_I | TIPO_IDR);
            revisar(
                api!(self.fl, nvEncUnlockBitstream)(self.enc, self.salida),
                "nvEncUnlockBitstream",
            )?;

            self.indice += 1;
            self.ultimo_pts = frame.pts;
            Ok(Paquete {
                pts: frame.pts,
                clave,
                datos,
            })
        }
    }

    /// Vacía lo que quede dentro del encoder. Con GOP IPPP suele ser vacío.
    pub fn terminar(&mut self) -> Resultado<Vec<Paquete>> {
        let mut salida = Vec::new();
        unsafe {
            let pts = self.ultimo_pts;
            self.pic.encodePicFlags = EOS;
            revisar(
                api!(self.fl, nvEncEncodePicture)(self.enc, &mut self.pic),
                "nvEncEncodePicture(EOS)",
            )?;
            loop {
                if api!(self.fl, nvEncLockBitstream)(self.enc, &mut self.lock) != 0 {
                    break;
                }
                let n = self.lock.bitstreamSizeInBytes as usize;
                if n > 0 {
                    salida.push(Paquete {
                        pts,
                        clave: false,
                        datos: std::slice::from_raw_parts(
                            self.lock.bitstreamBufferPtr as *const u8,
                            n,
                        )
                        .to_vec(),
                    });
                }
                revisar(
                    api!(self.fl, nvEncUnlockBitstream)(self.enc, self.salida),
                    "nvEncUnlockBitstream",
                )?;
                if n == 0 {
                    break;
                }
            }
        }
        Ok(salida)
    }
}

impl Drop for Codificador {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.fl.nvEncDestroyBitstreamBuffer {
                let _ = f(self.enc, self.salida);
            }
            if let Some(f) = self.fl.nvEncDestroyInputBuffer {
                let _ = f(self.enc, self.entrada);
            }
            if let Some(f) = self.fl.nvEncDestroyEncoder {
                let _ = f(self.enc);
            }
        }
    }
}
