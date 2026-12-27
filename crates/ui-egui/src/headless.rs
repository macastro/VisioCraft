//! Headless screenshots of the whole interface: runs the UI in an offscreen egui context and
//! rasterizes its triangles in software (no GPU, no window, no focus stealing). Used by the
//! control channel's `ui.screenshot` and the `ui_shot` example.

use std::collections::HashMap;

use egui::{Color32, Pos2, RawInput, TextureId};

use crate::VisioApp;

struct Tex {
    w: usize,
    h: usize,
    px: Vec<Color32>,
}

fn apply_delta(textures: &mut HashMap<TextureId, Tex>, delta: &egui::TexturesDelta) {
    for (id, d) in delta.set.iter().flat_map(|(id, ds)| ds.iter().map(move |d| (id, d))) {
        let egui::ImageData::Color(img) = &d.image;
        match d.pos {
            None => {
                textures.insert(*id, Tex { w: img.size[0], h: img.size[1], px: img.pixels.clone() });
            }
            Some([x0, y0]) => {
                if let Some(t) = textures.get_mut(id) {
                    for y in 0..img.size[1] {
                        for x in 0..img.size[0] {
                            if let (Some(dst), Some(src)) = (t.px.get_mut((y0 + y) * t.w + x0 + x), img.pixels.get(y * img.size[0] + x)) {
                                *dst = *src;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn sample(t: &Tex, u: f32, v: f32) -> [f32; 4] {
    let x = ((u * t.w as f32 - 0.5).round() as isize).clamp(0, t.w as isize - 1) as usize;
    let y = ((v * t.h as f32 - 0.5).round() as isize).clamp(0, t.h as isize - 1) as usize;
    let c = t.px.get(y * t.w + x).copied().unwrap_or(Color32::WHITE);
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0]
}

fn edge(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Rasterizes egui's tessellated output into premultiplied RGBA.
fn raster(prims: &[egui::ClippedPrimitive], textures: &HashMap<TextureId, Tex>, w: usize, h: usize, ppp: f32) -> Vec<[f32; 4]> {
    let mut buf = vec![[0.0f32; 4]; w * h];
    for p in prims {
        let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else { continue };
        let tex = textures.get(&mesh.texture_id);
        let clip = p.clip_rect;
        let (cx0, cy0, cx1, cy1) = (
            (clip.min.x * ppp).max(0.0) as usize,
            (clip.min.y * ppp).max(0.0) as usize,
            ((clip.max.x * ppp).ceil() as usize).min(w),
            ((clip.max.y * ppp).ceil() as usize).min(h),
        );
        for tri in mesh.indices.chunks(3) {
            let (Some(a), Some(b), Some(c)) = (
                tri.first().and_then(|i| mesh.vertices.get(*i as usize)),
                tri.get(1).and_then(|i| mesh.vertices.get(*i as usize)),
                tri.get(2).and_then(|i| mesh.vertices.get(*i as usize)),
            ) else {
                continue;
            };
            let (pa, pb, pc) =
                (Pos2::new(a.pos.x * ppp, a.pos.y * ppp), Pos2::new(b.pos.x * ppp, b.pos.y * ppp), Pos2::new(c.pos.x * ppp, c.pos.y * ppp));
            let area = edge(pa, pb, pc);
            if area.abs() < 1e-6 {
                continue;
            }
            let x0 = (pa.x.min(pb.x).min(pc.x).floor().max(cx0 as f32)) as usize;
            let x1 = (pa.x.max(pb.x).max(pc.x).ceil().min(cx1 as f32)) as usize;
            let y0 = (pa.y.min(pb.y).min(pc.y).floor().max(cy0 as f32)) as usize;
            let y1 = (pa.y.max(pb.y).max(pc.y).ceil().min(cy1 as f32)) as usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let (w0, w1, w2) = (edge(pb, pc, q) / area, edge(pc, pa, q) / area, edge(pa, pb, q) / area);
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let col = |f: fn(&Color32) -> u8| (f(&a.color) as f32 * w0 + f(&b.color) as f32 * w1 + f(&c.color) as f32 * w2) / 255.0;
                    let vc = [col(Color32::r), col(Color32::g), col(Color32::b), col(Color32::a)];
                    let u = a.uv.x * w0 + b.uv.x * w1 + c.uv.x * w2;
                    let v = a.uv.y * w0 + b.uv.y * w1 + c.uv.y * w2;
                    let tc = tex.map(|t| sample(t, u, v)).unwrap_or([1.0; 4]);
                    let src = [vc[0] * tc[0], vc[1] * tc[1], vc[2] * tc[2], vc[3] * tc[3]];
                    if let Some(d) = buf.get_mut(y * w + x) {
                        let k = 1.0 - src[3];
                        *d = [src[0] + d[0] * k, src[1] + d[1] * k, src[2] + d[2] * k, src[3] + d[3] * k];
                    }
                }
            }
        }
    }
    buf
}

/// Renders the interface at `w`×`h` (points = pixels) and returns PNG bytes.
pub fn screenshot(app: &mut VisioApp, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let (w, h) = (w.clamp(320, 4096), h.clamp(240, 4096));
    let ctx = egui::Context::default();
    app.reset_texture_caches();
    let mut textures: HashMap<TextureId, Tex> = HashMap::new();
    let mut last = None;
    for _ in 0..4 {
        // Windows and menus as they end up, not half faded in (the first frame sets the user's look).
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32))), ..RawInput::default() };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        apply_delta(&mut textures, &out.textures_delta);
        out.textures_delta.clear();
        last = Some(out);
    }
    app.reset_texture_caches();
    let out = last.ok_or("no frame")?;
    let ppp = out.pixels_per_point;
    let prims = ctx.tessellate(out.shapes, ppp);
    let (pw, ph) = ((w as f32 * ppp) as usize, (h as f32 * ppp) as usize);
    let buf = raster(&prims, &textures, pw, ph, ppp);
    let mut pm = tiny_skia::Pixmap::new(pw as u32, ph as u32).ok_or("bad size")?;
    for (dst, s) in pm.pixels_mut().iter_mut().zip(buf) {
        let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = to(s[3]).max(1);
        *dst = tiny_skia::PremultipliedColorU8::from_rgba(to(s[0]).min(a), to(s[1]).min(a), to(s[2]).min(a), 255)
            .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
    }
    pm.encode_png().map_err(|e| e.to_string())
}
