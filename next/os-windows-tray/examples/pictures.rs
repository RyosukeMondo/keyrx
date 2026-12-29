//! Writes the signs as `.bmp` files, to look at them: `pictures FOLDER`.
use keyrx_os_windows_tray::picture::{draw, Look};

fn main() -> std::io::Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let mut rows = vec![Vec::new(); 64];
    for look in [Look::On, Look::Off, Look::Trouble] {
        for size in [16u16, 24, 32, 64] {
            let points = draw(look, size);
            for (y, row) in rows.iter_mut().enumerate() {
                for x in 0..usize::from(size) + 6 {
                    let at = (x < usize::from(size)).then(|| points.get(y * usize::from(size) + x));
                    let [b, g, r, a] = at.flatten().copied().unwrap_or_default();
                    let on_white = |part: u8| {
                        let whole = u32::from(part) * u32::from(a) + 240 * (255 - u32::from(a));
                        u8::try_from(whole / 255).unwrap_or(255)
                    };
                    row.extend([on_white(b), on_white(g), on_white(r), 255]);
                }
            }
        }
    }
    let width = u32::try_from(rows.first().map_or(0, Vec::len) / 4).unwrap_or(0);
    let mut file = b"BM".to_vec();
    let bytes = 54 + width * 4 * 64;
    for number in [bytes, 0, 54, 40, width, 64, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        file.extend(number.to_le_bytes());
    }
    file.extend(rows.iter().rev().flatten());
    std::fs::write(std::path::Path::new(&folder).join("signs.bmp"), file)
}
