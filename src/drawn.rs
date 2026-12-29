//! Draws a picture from `pictures.rs`: the background (SVG, drawn by resvg), the hand-drawn
//! writing on it, and the meaning under the writing (DirectWrite, with the app's own fonts).
//!
//! A picture is drawn once, at the monitor's size, whenever it changes, and from then on it is
//! just a bitmap like a photo. Nothing is redrawn while it is on screen.

use crate::gallery::{Room, Writing};
use crate::pictures::{Picture, TAKBIR};
use crate::render::{load_font, parse_hex};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use windows::core::{w, Interface, Result};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_numerics::{Matrix3x2, Vector2};

/// The soft halo behind the writing is worked out at an eighth of the size.
const Q: usize = 8;

fn pixmap(w: u32, h: u32) -> Result<Pixmap> {
    Pixmap::new(w.max(1), h.max(1)).ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))
}

fn tree(svg: &[u8]) -> Result<Tree> {
    Tree::from_data(svg, &Options::default()).map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))
}

fn rgb(hex: &str) -> [f32; 3] {
    parse_hex(hex).unwrap_or([1.0; 3]).map(|v| v * 255.0)
}

/// Colour and strength of the soft panel at `x` (0 to 1) across it.
fn veil_at(veil: &[(f32, &str, f32)], x: f32) -> ([f32; 3], f32) {
    if x < 0.0 {
        return ([0.0; 3], 0.0);
    }
    let i = veil.iter().position(|s| s.0 > x).unwrap_or(veil.len() - 1).max(1);
    let (a, b) = (&veil[i - 1], &veil[i]);
    let k = ((x - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0);
    let (ca, cb) = (rgb(a.1), rgb(b.1));
    ([0, 1, 2].map(|j| ca[j] + (cb[j] - ca[j]) * k), a.2 + (b.2 - a.2) * k)
}

/// Three box blurs: close to a Gaussian, and the same speed for any radius.
fn blur(m: &mut [f32], w: usize, h: usize, r: usize) {
    let mut line = vec![0.0f32; w.max(h)];
    let mut pass = |m: &mut [f32], start: usize, step: usize, n: usize| {
        let mut sum: f32 = (0..=r.min(n - 1)).map(|i| m[start + i * step]).sum();
        for (i, l) in line[..n].iter_mut().enumerate() {
            *l = sum / (2 * r + 1) as f32;
            if i + r + 1 < n {
                sum += m[start + (i + r + 1) * step];
            }
            if i >= r {
                sum -= m[start + (i - r) * step];
            }
        }
        for i in 0..n {
            m[start + i * step] = line[i];
        }
    };
    for _ in 0..3 {
        for y in 0..h {
            pass(m, y * w, 1, w);
        }
        for x in 0..w {
            pass(m, x, w, h);
        }
    }
}

/// The writing's box in pixels: left, top, scale.
struct Place {
    x: f32,
    y: f32,
    z: f32,
}

/// Draws picture `p` at `w`×`h`. Room on the right moves the picture left; room on the left
/// mirrors that, but never the writing, so the writing stays on the free side.
pub fn render(p: &Picture, writing: Writing, w: u32, h: u32, room: Room, en_font: &str) -> Result<IWICBitmap> {
    let flip = room == Room::Left;
    let shift = if room == Room::None { 0.0 } else { p.shift };
    let (wf, hf) = (w as f32, h as f32);
    let s = (wf / 1600.0).max(hf / 900.0);
    let (ox, oy) = ((wf - 1600.0 * s) / 2.0, (hf - 900.0 * s) / 2.0);

    // ---- the background, moved left; its mirror image fills the gap ----
    let mut pm = pixmap(w, h)?;
    {
        let tree = tree(p.svg)?;
        resvg::render(&tree, Transform::from_row(s, 0.0, 0.0, s, ox - shift * s, oy), &mut pm.as_mut());
        let seam = (ox + (1600.0 - shift) * s).round().max(0.0) as u32;
        if shift > 0.0 && seam < w {
            let mut strip = pixmap(w - seam, h)?;
            resvg::render(&tree, Transform::from_row(-s, 0.0, 0.0, s, ox + (3200.0 - shift) * s - seam as f32, oy), &mut strip.as_mut());
            let (row, part) = (w as usize * 4, (w - seam) as usize * 4);
            for (to, from) in pm.data_mut().chunks_exact_mut(row).zip(strip.data().chunks_exact(part)) {
                to[row - part..].copy_from_slice(from);
            }
        }
    }

    // ---- RGBA to BGRA, the wash under the writing, paper grain, and mirroring ----
    let art = match writing {
        Writing::Own => p.art.as_ref(),
        Writing::Takbir => Some(&TAKBIR),
        Writing::None => None,
    };
    let dim = art.and_then(|a| a.dim).map(|(c, a)| (rgb(c), a));
    // the prayer moment stands on the soft panel, so that goes under its writing
    let panel: Vec<([f32; 3], f32)> = if writing == Writing::Takbir { (0..w).map(|x| veil_at(p.veil, (x as f32 / wf - 0.5625) / 0.4375)).collect() } else { vec![] };
    let mut seed: u32 = 0x9E37_79B9;
    for row in pm.data_mut().chunks_exact_mut(w as usize * 4) {
        for (x, px) in row.chunks_exact_mut(4).enumerate() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            // two random numbers from 0 to 1
            let (a, b) = ((seed & 0xFFFF) as f32 / 65535.0, (seed >> 16) as f32 / 65535.0);
            let n = 0.5 + (a + b - 1.0) * 0.3;
            let keep = 1.0 - (p.noise * (2.0 * n - 0.6)).max(0.0);
            // a hair of noise in every picture, so soft skies show no bands
            let hair = (a - 0.5) * 3.0;
            let mut c = [px[2] as f32, px[1] as f32, px[0] as f32];
            if let Some(([r, g, b], k)) = dim {
                c = [c[0] + (b - c[0]) * k, c[1] + (g - c[1]) * k, c[2] + (r - c[2]) * k];
            }
            if let Some(&([r, g, b], k)) = panel.get(x) {
                c = [c[0] + (b - c[0]) * k, c[1] + (g - c[1]) * k, c[2] + (r - c[2]) * k];
            }
            for (to, v) in px.iter_mut().zip(c) {
                *to = (v * keep + hair).clamp(0.0, 255.0) as u8;
            }
            px[3] = 255;
        }
        if flip {
            let mut i = 0;
            let mut j = row.len() - 4;
            while i < j {
                for k in 0..4 {
                    row.swap(i + k, j + k);
                }
                i += 4;
                j -= 4;
            }
        }
    }

    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = |pm: &Pixmap| wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, pm.data());
        let Some(art) = art else { return bitmap(&pm) };

        // ---- where the writing goes ----
        let mut words = 620.0; // widest line of the meaning
        let (centre, place) = if writing == Writing::Takbir {
            let z = (0.24 * wf / art.w).min(0.3444 * hf / art.h);
            let c = if flip { 0.187 } else { 0.813 } * wf;
            (c, Place { x: c - art.w * z / 2.0, y: 0.511 * hf - art.h * z, z })
        } else {
            // Wide screens cut off the top and tall ones the sides, and the clock takes its part:
            // keep the writing inside what is left.
            let (mut l, mut r) = ((-ox / s).max(0.0) + 40.0, ((wf - ox) / s).min(1600.0) - 40.0);
            match room {
                Room::Right => r = r.min((wf * 0.64 - ox) / s),
                Room::Left => l = l.max((wf * 0.36 - ox) / s),
                Room::None => {}
            }
            let top = art.top.max(-oy / s + 26.0);
            let z = (art.max_w.min(r - l) / art.w).min((art.max_h - (top - art.top) * 0.6) / art.h);
            let half = art.w * z / 2.0;
            let c = match room {
                Room::Left => 1600.0 - art.x,
                Room::Right => art.x,
                Room::None => art.x + p.shift,
            };
            let c = c.clamp(l + half, (r - half).max(l + half));
            words = (r - l).min(620.0);
            (ox + c * s, Place { x: ox + (c - half) * s, y: oy + top * s, z: z * s })
        };
        // the prayer moment is written in the picture's own text colour
        let (ink, ink2) = if writing == Writing::Takbir { (p.ink, p.ink) } else { (art.ink, art.ink2) };
        let light_ink = { let [r, g, b] = rgb(ink); 0.2126 * r + 0.7152 * g + 0.0722 * b > 127.0 };

        // ---- the meaning under it ----
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
        let loader = dwrite.CreateInMemoryFontFileLoader()?;
        dwrite.RegisterFontFileLoader(&loader)?;
        let result = (|| -> Result<IWICBitmap> {
            let list = crate::assets::ENGLISH_FONTS;
            let font = load_font(&dwrite, &loader, list.iter().find(|f| f.name == en_font).unwrap_or(&list[0]))?;
            let layout = |text: &str, size: f32, width: f32| -> Result<(IDWriteTextLayout, f32)> {
                let fmt = dwrite.CreateTextFormat(&font.1, &font.0.cast::<IDWriteFontCollection>()?, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(1.0), w!("en-us"))?;
                fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                let wide: Vec<u16> = text.encode_utf16().collect();
                let l = dwrite.CreateTextLayout(&wide, &fmt, width.max(1.0), 100_000.0)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m)?;
                Ok((l, m.height))
            };
            let mut items: Vec<(IDWriteTextLayout, f32, f32, f32)> = vec![]; // layout, x, y, opacity
            if !art.meaning.is_empty() {
                // smaller letters where the space is narrow, but never tiny
                let k = s * (words / 620.0).max(0.55);
                let (size, mut width) = (23.0 * k, words * s);
                let (_, tall) = layout(art.meaning, size, width)?;
                // two lines of about the same length, never one lonely word
                while tall > size * 1.8 && layout(art.meaning, size, width - 12.0 * s)?.1 <= tall + 1.0 {
                    width -= 12.0 * s;
                }
                let x = (centre - width / 2.0).clamp(0.0, (wf - width).max(0.0));
                let y = place.y + art.h * place.z + 20.0 * s;
                items.push((layout(art.meaning, size, width)?.0, x, y, 0.96));
                if !art.reference.is_empty() {
                    items.push((layout(art.reference, 17.0 * k, width)?.0, x, y + tall + 6.0 * s, 0.86));
                }
            }

            // ---- the writing's own shape, and a soft halo behind it and the meaning ----
            let (aw, ah) = ((art.w * place.z).ceil() as u32 + 1, (art.h * place.z).ceil() as u32 + 1);
            let (ax, ay) = (place.x.floor() as i32, place.y.floor() as i32);
            let mut shape = pixmap(aw, ah)?;
            resvg::render(&tree(art.svg)?, Transform::from_row(place.z, 0.0, 0.0, place.z, place.x.fract(), place.y.fract()), &mut shape.as_mut());
            let (qw, qh) = ((w as usize).div_ceil(Q), (h as usize).div_ceil(Q));
            let mut halo = vec![0.0f32; qw * qh];
            for (i, px) in shape.data().chunks_exact(4).enumerate() {
                let (x, y) = (ax + (i as u32 % aw) as i32, ay + (i as u32 / aw) as i32);
                if px[3] > 0 && x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                    halo[y as usize / Q * qw + x as usize / Q] += px[3] as f32 / (255 * Q * Q) as f32;
                }
            }
            // a blur of 15 units, like the design
            let sigma = 15.0 * s / Q as f32;
            blur(&mut halo, qw, qh, (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize);
            halo.iter_mut().for_each(|v| *v *= if light_ink { 0.55 } else { 0.5 });
            if !items.is_empty() {
                let small = wic.CreateBitmap(qw as u32, qh as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
                let t = factory.CreateWicBitmapRenderTarget(&small, &props)?;
                t.BeginDraw();
                t.Clear(None);
                t.SetTransform(&Matrix3x2::scale(1.0 / Q as f32, 1.0 / Q as f32));
                let white = t.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
                for (l, x, y, _) in &items {
                    t.DrawTextLayout(Vector2 { X: *x, Y: *y }, l, &white, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
                t.EndDraw(None, None)?;
                let mut raw = vec![0u8; qw * qh * 4];
                small.CopyPixels(std::ptr::null(), qw as u32 * 4, &mut raw)?;
                let mut text: Vec<f32> = raw.chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
                blur(&mut text, qw, qh, (20.0 * s / Q as f32).round().max(1.0) as usize);
                for (v, t) in halo.iter_mut().zip(text) {
                    *v = v.max((t * 2.2).min(1.0) * if light_ink { 0.62 } else { 0.5 });
                }
            }
            let glow = if light_ink { 6.0 } else { 255.0 };
            let at = |x: usize, y: usize| halo[y.min(qh - 1) * qw + x.min(qw - 1)];
            // the middle of a small cell is half a cell in
            let cell = |v: usize| { let f = ((v as f32 + 0.5) / Q as f32 - 0.5).max(0.0); (f as usize, f.fract()) };
            for (y, row) in pm.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
                let (yi, fy) = cell(y);
                if halo[yi * qw..((yi + 2) * qw).min(halo.len())].iter().all(|v| *v < 0.004) {
                    continue;
                }
                for (x, px) in row.chunks_exact_mut(4).enumerate() {
                    let (xi, fx) = cell(x);
                    let k = (at(xi, yi) * (1.0 - fx) + at(xi + 1, yi) * fx) * (1.0 - fy) + (at(xi, yi + 1) * (1.0 - fx) + at(xi + 1, yi + 1) * fx) * fy;
                    if k > 0.004 {
                        for v in &mut px[..3] {
                            *v = (*v as f32 * (1.0 - k) + glow * k) as u8;
                        }
                    }
                }
            }

            // ---- the writing, its ink a little deeper towards the bottom ----
            let (top, end) = (rgb(ink), rgb(ink2));
            for (i, px) in shape.data().chunks_exact(4).enumerate() {
                let (x, y) = (ax + (i as u32 % aw) as i32, ay + (i as u32 / aw) as i32);
                if px[3] == 0 || x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let (a, k) = (px[3] as f32 / 255.0, (i as u32 / aw) as f32 / ah as f32);
                let to = &mut pm.data_mut()[(y as usize * w as usize + x as usize) * 4..][..3];
                for (j, v) in to.iter_mut().enumerate() {
                    let c = top[2 - j] + (end[2 - j] - top[2 - j]) * k;
                    *v = (*v as f32 * (1.0 - a) + c * a) as u8;
                }
            }
            drop(shape);

            let bmp = bitmap(&pm)?;
            if !items.is_empty() {
                let t = factory.CreateWicBitmapRenderTarget(&bmp, &props)?;
                let [r, g, b] = top.map(|v| v / 255.0);
                t.BeginDraw();
                for (l, x, y, a) in &items {
                    t.DrawTextLayout(Vector2 { X: *x, Y: *y }, l, &t.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a: *a }, None)?, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
                t.EndDraw(None, None)?;
            }
            Ok(bmp)
        })();
        let _ = dwrite.UnregisterFontFileLoader(&loader);
        result
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::Art;
    use crate::pictures::{PICTURES, PLACES};

    #[test]
    fn every_drawing_opens() {
        for p in PICTURES.iter().chain(PLACES.iter().flat_map(|p| p.times.iter())) {
            let t = tree(p.svg).unwrap_or_else(|e| panic!("{}: {e}", p.id));
            assert_eq!((t.size().width(), t.size().height()), (1600.0, 900.0), "{}", p.id);
            if let Some(Art { svg, w, h, .. }) = &p.art {
                let t = tree(svg).unwrap();
                assert_eq!((t.size().width(), t.size().height()), (*w, *h), "{}", p.id);
            }
        }
        assert!(tree(TAKBIR.svg).is_ok());
    }
}
