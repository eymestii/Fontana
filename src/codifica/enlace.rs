use super::tipos::{Codec, Preset, Resultado};

mod bruto {
    #![allow(
        unused_imports,
        non_upper_case_globals,
        non_camel_case_types,
        non_snake_case,
        dead_code,
        improper_ctypes,
        clippy::all
    )]
    include!("bruto.rs");
}
pub use bruto::*;

pub const API: u32 = 13 | (1 << 24);
pub const fn v(n: u32) -> u32 {
    API | (n << 16) | (0x7 << 28)
}
pub const fn v_bit(n: u32) -> u32 {
    v(n) | (1 << 31)
}


const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> GUID {
    GUID { Data1: a, Data2: b, Data3: c, Data4: d }
}

const G_H264: GUID = guid(0x6bc82762, 0x4e63, 0x4ca4, [
    0xaa, 0x85, 0x1e, 0x50, 0xf3, 0x21, 0xf6, 0xbf,
]);
const G_HEVC: GUID = guid(0x790cdc88, 0x4522, 0x4d7b, [
    0x94, 0x25, 0xbd, 0xa9, 0x97, 0x5f, 0x76, 0x03,
]);
const G_AV1: GUID = guid(0x0a352289, 0x0aa7, 0x4759, [
    0x86, 0x2d, 0x5d, 0x15, 0xcd, 0x16, 0xd2, 0x54,
]);
const G_P1: GUID = guid(0xfc0a8d3e, 0x45f8, 0x4cf8, [
    0x80, 0xc7, 0x29, 0x88, 0x71, 0x59, 0x0e, 0xbf,
]);
const G_P2: GUID = guid(0xf581cfb8, 0x88d6, 0x4381, [
    0x93, 0xf0, 0xdf, 0x13, 0xf9, 0xc2, 0x7d, 0xab,
]);
const G_P3: GUID = guid(0x36850110, 0x3a07, 0x441f, [
    0x94, 0xd5, 0x36, 0x70, 0x63, 0x1f, 0x91, 0xf6,
]);
const G_P4: GUID = guid(0x90a7b826, 0xdf06, 0x4862, [
    0xb9, 0xd2, 0xcd, 0x6d, 0x73, 0xa0, 0x86, 0x81,
]);
const G_P5: GUID = guid(0x21c6e6b4, 0x297a, 0x4cba, [
    0x99, 0x8f, 0xb6, 0xcb, 0xde, 0x72, 0xad, 0xe3,
]);
const G_P6: GUID = guid(0x8e75c279, 0x6299, 0x4ab6, [
    0x83, 0x02, 0x0b, 0x21, 0x5a, 0x33, 0x5c, 0xf5,
]);
const G_P7: GUID = guid(0x84848c12, 0x6f71, 0x4c13, [
    0x93, 0x1b, 0x53, 0xe2, 0x83, 0xf5, 0x79, 0x74,
]);

impl Codec {
    pub(crate) fn guid(self) -> GUID {
        match self {
            Codec::H264 => G_H264,
            Codec::Hevc => G_HEVC,
            Codec::Av1 => G_AV1,
        }
    }
}

impl Preset {
    pub(crate) fn guid(self) -> GUID {
        match self {
            Preset::P1 => G_P1,
            Preset::P2 => G_P2,
            Preset::P3 => G_P3,
            Preset::P4 => G_P4,
            Preset::P5 => G_P5,
            Preset::P6 => G_P6,
            Preset::P7 => G_P7,
        }
    }
}

pub const NV12: u32 = 1;
pub const CUDA: u32 = 1;
pub const TIPO_I: u32 = 2;
pub const TIPO_IDR: u32 = 3;
pub const EOS: u32 = 8;

macro_rules! api {
    ($fl:expr, $n:ident) => {
        $fl.$n.ok_or(concat!(stringify!($n), " no disponible"))?
    };
}
pub(crate) use api;

pub fn revisar(st: u32, que: &str) -> Resultado<()> {
    if st == 0 {
        Ok(())
    } else {
        Err(format!("{que}: NVENC error {st}"))
    }
}
