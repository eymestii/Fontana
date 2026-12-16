pub fn bgrx_a_nv12(
    datos: &[u8],
    ancho: u32,
    alto: u32,
    stride: usize,
) -> Vec<u8> {
    let (w, h) = ((ancho & !1) as usize, (alto & !1) as usize);
    let mut y = vec![0u8; w * h];
    let mut uv = vec![0u8; w * h / 2];
    for fila in 0..h {
        let base = fila * stride;
        for col in 0..w {
            let p = base + col * 4;
            let (b, g, r) = (datos[p] as i32, datos[p + 1] as i32, datos[p + 2] as i32);
            y[fila * w + col] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
            if fila % 2 == 0 && col % 2 == 0 {
                let d = (fila / 2) * w + col;
                uv[d] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
                uv[d + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
            }
        }
    }
    y.extend_from_slice(&uv);
    y
}
