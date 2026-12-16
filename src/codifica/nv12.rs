use crate::normaliza::tipos::FrameVideo;

pub unsafe fn subir(
    frame: &FrameVideo,
    dst: *mut u8,
    dst_pitch: usize,
    ancho: usize,
    alto: usize,
) {
    let src_stride = frame.stride as usize;
    let src = frame.datos.as_ptr();
    if src_stride == dst_pitch {
        std::ptr::copy_nonoverlapping(src, dst, src_stride * alto * 3 / 2);
        return;
    }
    for fila in 0..alto {
        std::ptr::copy_nonoverlapping(
            src.add(fila * src_stride),
            dst.add(fila * dst_pitch),
            ancho,
        );
    }
    let uv_src = src.add(src_stride * alto);
    let uv_dst = dst.add(dst_pitch * alto);
    for fila in 0..alto / 2 {
        std::ptr::copy_nonoverlapping(
            uv_src.add(fila * src_stride),
            uv_dst.add(fila * dst_pitch),
            ancho,
        );
    }
}
