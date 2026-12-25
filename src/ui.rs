//! Everything drawn over the picture, in the manner of the icon: slanted white blocks that leave a
//! trail of colours, the green star of the lens, the pink light.
use crate::gfx::*;

pub const INK: Rgb = [5, 8, 7];
const WHITE: Rgb = [255; 3];
const PINK: Rgb = [255, 45, 111];
const MINT: Rgb = [40, 255, 154];
/// The colours of the trail in the icon, nearest first.
const TRAIL: [Rgb; 8] = [[31, 235, 255], [31, 137, 255], [35, 31, 255], [130, 31, 255], [231, 31, 255], [255, 31, 179], [255, 31, 78], [255, 84, 31]];
const LEAN: f32 = 0.158;

struct Glyph { w: i32, off: i32, go: i32, at: usize }
pub struct Face { h: i32, map: [Option<Glyph>; 128], px: &'static [u8] }
impl Face {
    fn new(b: &'static [u8]) -> Face {
        let n = b[1] as usize; let mut f = Face { h: b[0] as i32, map: [const { None }; 128], px: &b[2 + n * 4..] }; let mut at = 0;
        for g in b[2..2 + n * 4].chunks_exact(4) { f.map[g[0] as usize & 127] = Some(Glyph { w: g[1] as i32, off: g[2] as i8 as i32, go: g[3] as i32, at }); at += g[1] as usize * b[0] as usize; }
        f
    }
    fn width(&self, s: &str) -> i32 { s.bytes().filter_map(|c| self.map[c as usize & 127].as_ref()).map(|g| g.go).sum() }
}
#[derive(Clone, Copy, PartialEq)] pub enum Page { Look, Wait, Leave, Live, Slow, Fast }
/// `t`: seconds on this page. `left`: seconds to stay away. `used`: how full the store of slow time is, 0 to 1.
pub struct View { pub page: Page, pub t: f32, pub left: u32, pub done: f32, pub used: f32, pub speed: f32 }
pub struct Ui { s: Face, m: Face, x: Face }

fn blend(cv: &mut Canvas, x: i32, y: i32, c: Rgb, a: f32) {
    let k = (a * 256.0) as i32;
    if k > 0 && (0..W).contains(&x) && (0..H).contains(&y) { let p = &mut cv.px[(y * W + x) as usize]; *p = if k >= 255 { c } else { std::array::from_fn(|i| (p[i] as i32 + ((c[i] as i32 - p[i] as i32) * k >> 8)) as u8) }; }
}
/// A leaning block with round corners and smooth edges.
fn slab(cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
    let (hw, hh) = (w / 2.0, h / 2.0); let (cx, cy) = (x + hw, y + hh);
    for j in (y as i32 - 1).max(0)..((y + h) as i32 + 2).min(H) {
        // each row: where it starts and ends, soft only at the two ends
        let dy = j as f32 + 0.5 - cy; let up = (hh + 0.5 - dy.abs()).clamp(0.0, 1.0) * a; if up <= 0.0 { continue; }
        let q = (dy.abs() - hh + r).clamp(0.0, r); let ext = hw - r + (r * r - q * q).max(0.0).sqrt();
        let mid = cx - dy * LEAN; let (l, e) = (mid - ext, mid + ext);
        for i in ((l - 0.5) as i32).max(0)..((e + 1.5) as i32).min(W) {
            let p = i as f32 + 0.5; blend(cv, i, j, c, ((p - l + 0.5).min(e - p + 0.5)).clamp(0.0, 1.0) * up);
        }
    }
}
/// A block with `n` coloured copies behind it, `step` apart: the icon's camera, as a button.
fn trail(cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, n: usize, step: f32, c: Rgb, a: f32) {
    for i in (0..n).rev() {
        let o = x - step * (i + 1) as f32;
        slab(cv, o - 1.0, y - 1.0, w + 2.0, h + 2.0, r + 1.0, INK, a); slab(cv, o, y, w, h, r, TRAIL[i % 8], a);
    }
    slab(cv, x - 1.5, y - 1.5, w + 3.0, h + 3.0, r + 1.5, INK, a); slab(cv, x, y, w, h, r, c, a);
}
/// The star in the lens.
fn star(cv: &mut Canvas, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    let e = r.sqrt();
    for j in ((cy - r) as i32 - 1).max(0)..((cy + r) as i32 + 2).min(H) { for i in ((cx - r) as i32 - 1).max(0)..((cx + r) as i32 + 2).min(W) {
        let k = (0..4).filter(|n| { let (x, y) = (i as f32 + 0.25 + (n % 2) as f32 * 0.5 - cx, j as f32 + 0.25 + (n / 2) as f32 * 0.5 - cy); x.abs().sqrt() + y.abs().sqrt() < e }).count();
        blend(cv, i, j, c, k as f32 / 4.0 * a);
    } }
}
fn lens(cv: &mut Canvas, cx: f32, cy: f32, r: f32) {
    for j in (cy - r) as i32 - 2..=(cy + r) as i32 + 2 { for i in (cx - r) as i32 - 2..=(cx + r) as i32 + 2 {
        let d = (i as f32 + 0.5 - cx).hypot(j as f32 + 0.5 - cy);
        blend(cv, i, j, INK, (r + 1.5 - d).clamp(0.0, 1.0)); blend(cv, i, j, WHITE, (r - d).clamp(0.0, 1.0)); blend(cv, i, j, INK, (r - 2.0 - d).clamp(0.0, 1.0)); blend(cv, i, j, MINT, (r - 3.5 - d).clamp(0.0, 1.0));
    } }
    star(cv, cx, cy, r - 3.0, INK, 1.0);
}
/// Full colour from the colour wheel, 0 to 1, as strong as the icon's.
fn hue(h: f32) -> Rgb { let h = h.rem_euclid(1.0) * 6.0; [5.0f32, 3.0, 1.0].map(|n| { let k = (n + h).rem_euclid(6.0); (255.0 * (1.0 - 0.88 * k.min(4.0 - k).clamp(0.0, 1.0))) as u8 }) }
fn ease(t: f32) -> f32 { let t = 1.0 - t.clamp(0.0, 1.0); 1.0 - t * t * t }

impl Ui {
    pub fn load() -> Ui { Ui { s: Face::new(include_bytes!("../assets/s.fnt")), m: Face::new(include_bytes!("../assets/m.fnt")), x: Face::new(include_bytes!("../assets/x.fnt")) } }
    fn text(&self, cv: &mut Canvas, f: &Face, s: &str, x: f32, y: f32, c: Rgb, a: f32) {
        let mut x = x.round() as i32; let y = y.round() as i32;
        for ch in s.bytes() { let Some(g) = &f.map[ch as usize & 127] else { continue };
            for j in 0..f.h { for i in 0..g.w { let v = f.px[g.at + (j * g.w + i) as usize]; if v > 0 { blend(cv, x + g.off + i, y + j, c, v as f32 / 255.0 * a); } } }
            x += g.go;
        }
    }
    /// Words with their trail behind them.
    fn loud(&self, cv: &mut Canvas, f: &Face, s: &str, x: f32, y: f32, n: usize, step: f32, a: f32) {
        for i in (0..n).rev() { let o = x - step * (i + 1) as f32; self.text(cv, f, s, o + 1.0, y, INK, a); self.text(cv, f, s, o, y, TRAIL[i % 8], a); }
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0)] { self.text(cv, f, s, x + dx, y + dy, INK, a); }
        self.text(cv, f, s, x, y, WHITE, a);
    }
    /// A key and what it does, along the bottom. Gives back where it ends.
    fn hint(&self, cv: &mut Canvas, key: &str, what: &str, x: f32, a: f32) -> f32 {
        let (kw, tw) = (self.s.width(key) as f32 + 14.0, self.s.width(what) as f32); let y = 141.0;
        slab(cv, x + 2.0, y, kw + tw + 26.0, 22.0, 6.0, INK, 0.78 * a);
        trail(cv, x + 9.0, y, kw, 22.0, 6.0, 3, 4.0, WHITE, a);
        self.text(cv, &self.s, key, x + 16.0, y + 11.0 - self.s.h as f32 / 2.0 + 0.5, INK, a);
        self.text(cv, &self.s, what, x + kw + 18.0, y + 11.0 - self.s.h as f32 / 2.0 + 0.5, WHITE, a);
        x + kw + tw + 34.0
    }
    fn badge(&self, cv: &mut Canvas, s: &str, x: f32, n: usize, step: f32, back: Rgb, ink: Rgb, light: Option<Rgb>, a: f32) {
        let l = if light.is_some() { 12.0 } else { 0.0 }; let w = self.s.width(s) as f32 + 16.0 + l;
        trail(cv, x, 9.0, w, 21.0, 6.0, n, step, back, a);
        if let Some(c) = light { slab(cv, x + 7.0, 16.0, 7.0, 7.0, 3.0, c, a); }
        self.text(cv, &self.s, s, x + 8.0 + l, 19.5 - self.s.h as f32 / 2.0 + 0.5, ink, a);
    }
    /// The start: the camera races in, its copies fall into place behind it and the colours run
    /// through them while the real camera wakes up. `leave`: seconds since that is ready; the
    /// camera shoots off and pulls the live picture (already in `cv`) in behind it.
    pub fn intro(&self, cv: &mut Canvas, t: f32, leave: Option<f32>, what: &str) {
        const HOME: f32 = 200.0; let y = 62.0;
        let at = |i: f32| -> f32 {
            let k = ((t - i * 0.035) / 0.6).clamp(0.0, 1.0) - 1.0; let b = 1.0 + 2.1 * k * k * k + 1.1 * k * k; // a little too far, then back
            let x = -110.0 + (HOME - i * 15.0 + 110.0) * b;
            leave.map_or(x, |l| { let k = (l - i * 0.012).max(0.0) / 0.34; x + 420.0 * k * k })
        };
        let edge = if leave.is_some() { at(0.0) } else { -400.0 };
        for r in 0..H { let x = (edge + (62 - r) as f32 * LEAN).clamp(0.0, W as f32) as usize; cv.px[(r * W) as usize..((r + 1) * W) as usize][x..].fill(INK); }
        for i in (1..=17).rev() {
            let c = hue(0.44 + 0.062 * i as f32 - t * 0.35); let a = (1.0 - 0.055 * (i - 1) as f32).max(0.12);
            // still where the one before it is: nothing to see
            if at(i as f32) + 0.5 < at(i as f32 - 1.0) { self.cam(cv, at(i as f32), y, Some((c, a, at(i as f32 - 1.0)))); }
        }
        self.cam(cv, at(0.0), y, None);
        let a = leave.map_or(1.0, |l| 1.0 - l / 0.12); if a <= 0.0 { return; }
        let k = ease((t - 0.35) / 0.45); let n = "SANDEVISCAM";
        if t > 0.35 { self.loud(cv, &self.m, n, (W - self.m.width(n)) as f32 / 2.0 + 6.0 + 260.0 * (1.0 - k), 118.0, 4, 3.0 + 14.0 * (1.0 - k), a); }
        self.text(cv, &self.s, what, (W - self.s.width(what)) as f32 / 2.0, 146.0, MINT, ((t - 0.8) / 0.3).clamp(0.0, 1.0) * a);
    }
    /// The camera of the icon with its middle at x, y; or its outline in a colour, as
    /// far as the copy in front of it, at the third number, leaves it to be seen.
    fn cam(&self, cv: &mut Canvas, x: f32, y: f32, tint: Option<(Rgb, f32, f32)>) {
        const CAM: &[u8] = include_bytes!("../assets/cam.bin"); let (w, h) = (CAM[0] as i32, CAM[1] as i32);
        let front = tint.map_or(0, |t| t.2.round() as i32 - x.round() as i32);
        let (x, y) = (x.round() as i32 - w / 2, y as i32 - h / 2); let (from, to) = ((-x).clamp(0, w), (W - x).clamp(0, w));
        for j in 0..h {
            let row = &CAM[2 + (j * w * 6) as usize..][..(w * 6) as usize];
            let to = if tint.is_some() { to.min(front + row.chunks_exact(6).position(|p| p[4] > 250).unwrap_or(w as usize) as i32) } else { to };
            for i in from..to {
            let p = &row[(i * 6) as usize..][..6];
            match tint {
                None => if p[3] > 0 { blend(cv, x + i, y + j, [p[0], p[1], p[2]], p[3] as f32 / 255.0) },
                Some((c, a, _)) => if p[4] > 0 { blend(cv, x + i, y + j, mix(INK, c, p[5] as f32 / p[4] as f32), p[4] as f32 / 255.0 * a) },
            }
        } }
    }
    /// Bad news on a whole screen.
    pub fn sorry(&self, cv: &mut Canvas, big: &str, small: &str) {
        cv.px.fill(INK); lens(cv, 160.0, 34.0, 20.0);
        self.loud(cv, &self.m, big, (W - self.m.width(big)) as f32 / 2.0 + 6.0, 66.0, 4, 3.0, 1.0);
        self.text(cv, &self.s, small, (W - self.s.width(small)) as f32 / 2.0, 98.0, WHITE, 1.0); self.hint(cv, "Esc", "Close", 112.0, 1.0);
    }
    pub fn draw(&self, cv: &mut Canvas, v: &View) {
        let inn = ease(v.t / 0.35); // things slide in with their trail and settle
        match v.page {
            Page::Look | Page::Wait => {
                for (i, c) in [(3, TRAIL[3]), (2, TRAIL[1]), (1, TRAIL[0]), (0, WHITE)] { let o = i as f32 * -3.0;
                    for (x, d) in [(16.0, 0.0), (300.0, 1.0)] { for (y, e) in [(40.0, 0.0), (128.0, 1.0)] {
                        if i == 0 { slab(cv, x - d * 22.0 + if e > 0.0 { 1.0 } else { -1.0 }, y - e * 3.5, 24.0, 3.5, 1.5, c, 1.0); } slab(cv, x + o - d * 1.5 + if e > 0.0 { 1.5 } else { -1.5 }, y - e * 16.0, 3.5, 16.0, 1.5, c, 1.0);
                    } }
                }
                self.badge(cv, "Stand me up and keep me still", 22.0, 3, 4.0, INK, WHITE, None, 1.0);
                if v.page == Page::Wait { self.hint(cv, "OK", "One moment...", 12.0, 1.0); } else { self.hint(cv, "OK", "Learn this room", 12.0, 1.0); }
            }
            Page::Leave => {
                for p in &mut cv.px { *p = [p[0] / 5 + 4, p[1] / 5 + 6, p[2] / 5 + 6]; }
                let n = v.left.min(9).to_string(); let beat = (v.done * 97.0 / 33.0).fract();
                self.loud(cv, &self.x, &n, 172.0, 38.0, 8, 4.0 + 9.0 * ease(beat), 1.0);
                self.loud(cv, &self.m, "STEP OUT", (W - self.m.width("STEP OUT")) as f32 / 2.0 + 4.0, 8.0, 3, 3.0, 1.0);
                self.bar(cv, v.done, 148.0); 
            }
            Page::Live => {
                self.badge(cv, "LIVE", 12.0, 0, 0.0, INK, WHITE, Some(PINK), 1.0);
                let a = ((6.0 - v.t) / 0.4).clamp(0.0, 1.0);
                if a > 0.0 { let x = self.hint(cv, "OK", "Slow time", 12.0 - 40.0 * (1.0 - inn), a); self.hint(cv, "R", "New room", x + 4.0 - 40.0 * (1.0 - inn), a); }
            }
            Page::Slow | Page::Fast => {
                let fast = v.page == Page::Fast;
                let s = if fast { format!(">> x{:.0}", v.speed.max(1.0)) } else { "SLOW".into() };
                let step = if fast { 3.0 + v.speed.min(7.0) } else { 9.0 - 5.0 * inn };
                self.badge(cv, &s, 18.0 + step * 6.0, 6, step, WHITE, INK, None, 1.0);
                let a = if fast { 0.0 } else { ((3.0 - v.t) / 0.4).clamp(0.0, 1.0) };
                if a > 0.0 { self.hint(cv, "OK", "Catch up", 12.0 - 40.0 * (1.0 - inn), a); } else { self.bar(cv, v.used, 150.0); }
                // the lens blinks as time changes its pace
                if v.t < 0.3 { let k = v.t / 0.3; star(cv, 160.0, 85.0, 30.0 + 250.0 * k, if fast { WHITE } else { MINT }, 0.75 * (1.0 - k)); }
            }
        }
    }
    /// The trail as a measure, the lens at its head.
    fn bar(&self, cv: &mut Canvas, k: f32, y: f32) {
        let (x, w) = (16.0, 288.0); let k = k.clamp(0.0, 1.0);
        slab(cv, x - 2.0, y - 2.0, w + 4.0, 11.0, 5.0, INK, 0.8); slab(cv, x, y, w, 7.0, 3.0, [52, 58, 56], 0.9);
        let n = (k * 32.0).ceil() as i32; let end = w * k;
        for i in 0..n { let a = i as f32 * 9.0; let b = (a + 7.5).min(end); if b > a + 1.0 { let back = ((end - a) / 36.0).max(0.0); let c = back as usize; slab(cv, x + a, y, b - a, 7.0, 1.5, mix(TRAIL[c % 8], TRAIL[(c + 1) % 8], back.fract()), 1.0); } }
        lens(cv, x + end.max(4.0), y + 3.5, 10.0);
    }
}
