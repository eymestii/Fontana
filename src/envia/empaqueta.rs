use std::ptr;

use ffmpeg_next::{self as ffmpeg, codec, ffi, format, packet, Packet, Rational};

use super::tipos::CodecAudio;
use crate::codifica::{Codec, Resultado};

const MICROS: Rational = Rational(1, 1_000_000);
pub const PISTA_VIDEO: usize = 0;
pub const PISTA_AUDIO: usize = 1;
const PRE_SKIP: u16 = 312;
const AAC_CONFIG: [u8; 2] = [0x11, 0x90];

pub struct Empaquetador {
    salida: format::context::Output,
    codec: Codec,
    audio: CodecAudio,
    ancho: u32,
    alto: u32,
    abierto: bool,
    ultimo: [i64; 2],
}

fn opus_head() -> Vec<u8> {
    let mut h = b"OpusHead".to_vec();
    h.extend_from_slice(&[1, 2]);
    h.extend_from_slice(&PRE_SKIP.to_le_bytes());
    h.extend_from_slice(&48_000u32.to_le_bytes());
    h.extend_from_slice(&[0, 0, 0]);
    h
}

unsafe fn poner_extradata(par: *mut ffi::AVCodecParameters, datos: &[u8]) -> Resultado<()> {
    let n = datos.len() + ffi::AV_INPUT_BUFFER_PADDING_SIZE as usize;
    let copia = ffi::av_mallocz(n) as *mut u8;
    if copia.is_null() {
        return Err("sin memoria".into());
    }
    ptr::copy_nonoverlapping(datos.as_ptr(), copia, datos.len());
    (*par).extradata = copia;
    (*par).extradata_size = datos.len() as i32;
    Ok(())
}

impl Empaquetador {
    pub fn nuevo(
        url: &str,
        formato: &str,
        codec: Codec,
        audio: CodecAudio,
        ancho: u32,
        alto: u32,
    ) -> Resultado<Self> {
        ffmpeg::init().map_err(|e| e.to_string())?;
        format::network::init();
        let salida = format::output_as(&url, formato).map_err(|e| format!("{url}: {e}"))?;
        Ok(Self {
            salida,
            codec,
            audio,
            ancho,
            alto,
            abierto: false,
            ultimo: [-1; 2],
        })
    }

    pub fn abierto(&self) -> bool {
        self.abierto
    }

   
    pub fn abrir(&mut self, keyframe: &[u8]) -> Resultado<()> {
        let id = match self.codec {
            Codec::H264 => codec::Id::H264,
            Codec::Hevc => codec::Id::HEVC,
            Codec::Av1 => codec::Id::AV1,
        };
        unsafe {
            let mut v = self.salida.add_stream(id).map_err(|e| e.to_string())?;
            let st = v.as_mut_ptr();
            (*st).time_base = MICROS.into();
            let par = (*st).codecpar;
            (*par).codec_type = ffi::AVMediaType::AVMEDIA_TYPE_VIDEO;
            (*par).codec_id = id.into();
            (*par).width = self.ancho as i32;
            (*par).height = self.alto as i32;
            poner_extradata(par, keyframe)?;

            let mut a = self
                .salida
                .add_stream(match self.audio {
                    CodecAudio::Opus => codec::Id::OPUS,
                    CodecAudio::Aac => codec::Id::AAC,
                })
                .map_err(|e| e.to_string())?;
            let st = a.as_mut_ptr();
            (*st).time_base = MICROS.into();
            let par = (*st).codecpar;
            (*par).codec_type = ffi::AVMediaType::AVMEDIA_TYPE_AUDIO;
            (*par).sample_rate = 48_000;
            ffi::av_channel_layout_default(&mut (*par).ch_layout, 2);
            match self.audio {
                CodecAudio::Opus => {
                    (*par).codec_id = ffi::AVCodecID::AV_CODEC_ID_OPUS;
                    (*par).initial_padding = i32::from(PRE_SKIP);
                    poner_extradata(par, &opus_head())?;
                }
                CodecAudio::Aac => {
                    (*par).codec_id = ffi::AVCodecID::AV_CODEC_ID_AAC;
                    (*par).frame_size = 1024;
                    poner_extradata(par, &AAC_CONFIG)?;
                }
            }
        }
        self.salida.write_header().map_err(|e| e.to_string())?;
        self.abierto = true;
        Ok(())
    }

    pub fn escribir(&mut self, pista: usize, us: i64, clave: bool, datos: &[u8]) -> Resultado<()> {
        let us = us.max(self.ultimo[pista] + 1);
        self.ultimo[pista] = us;

        let destino = self.salida.stream(pista).ok_or("pista inexistente")?.time_base();
        let mut p = Packet::copy(datos);
        p.set_stream(pista);
        p.set_pts(Some(us));
        p.set_dts(Some(us));
        if clave {
            p.set_flags(packet::Flags::KEY);
        }
        p.rescale_ts(MICROS, destino);
        p.write_interleaved(&mut self.salida).map_err(|e| e.to_string())
    }

    pub fn cerrar(mut self) -> Resultado<()> {
        if !self.abierto {
            return Err("no llegó ningún keyframe: no se envió nada".into());
        }
        self.salida.write_trailer().map_err(|e| e.to_string())
    }
}
