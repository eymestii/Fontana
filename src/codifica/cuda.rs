use std::{ffi::c_void, ptr};
use libloading::Library;

pub struct Cuda {
    _lib: Library,
    pub ctx: *mut c_void,
    release: unsafe extern "C" fn(*mut c_void) -> i32,
}

impl Cuda {
    pub fn nuevo() -> Result<Self, String> {
        unsafe {
            let lib = Library::new("libcuda.so.1").map_err(|e| e.to_string())?;
            let init: libloading::Symbol<unsafe extern "C" fn(u32) -> i32> =
                lib.get(b"cuInit\0").map_err(|e| e.to_string())?;
            let get: libloading::Symbol<unsafe extern "C" fn(*mut i32, i32) -> i32> =
                lib.get(b"cuDeviceGet\0").map_err(|e| e.to_string())?;
            let retain: libloading::Symbol<
                unsafe extern "C" fn(*mut *mut c_void, i32) -> i32,
            > = lib
                .get(b"cuDevicePrimaryCtxRetain\0")
                .map_err(|e| e.to_string())?;
            let set: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> i32> =
                lib.get(b"cuCtxSetCurrent\0").map_err(|e| e.to_string())?;
            let release: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> i32> = lib
                .get(b"cuDevicePrimaryCtxRelease\0")
                .map_err(|e| e.to_string())?;

            if init(0) != 0 {
                return Err("cuInit".into());
            }
            let mut dev = 0i32;
            if get(&mut dev, 0) != 0 {
                return Err("cuDeviceGet".into());
            }
            let mut ctx: *mut c_void = ptr::null_mut();
            if retain(&mut ctx, dev) != 0 {
                return Err("cuDevicePrimaryCtxRetain".into());
            }
            if set(ctx) != 0 {
                return Err("cuCtxSetCurrent".into());
            }

            let release = *release;
            Ok(Self {
                _lib: lib,
                ctx,
                release,
            })
        }
    }
}

impl Drop for Cuda {
    fn drop(&mut self) {
        unsafe {
            (self.release)(self.ctx);
        }
    }
}
