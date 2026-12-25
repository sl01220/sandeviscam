//! The camera stands still: whatever differs from the room it learned is moving, and leaves coloured copies behind.
use crate::gfx::*;
use std::collections::VecDeque;

const N: usize = (W * H) as usize;
const BW: i32 = W / 4;
const BH: i32 = H / 4; // 42: the last two rows follow the row above
const KEEP: usize = 36;
/// A copy lives this many seconds; a new one comes at most this often.
const LIFE: f32 = 2.2;
const EVERY: f32 = 0.028;
/// Pictures it takes to learn the room, and the wait before that so people can step out.
pub const LEARN: u32 = 30;
pub const WAIT: u32 = 66;

/// `px`: brightness and mask of every pixel.
struct Ghost { px: Vec<[u8; 2]>, hue: Rgb, age: f32, area: [usize; 4] }
/// A helper lets the camera go first when the processor is full.
fn aside() {
    // SAFETY: changes only the thread that calls it.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 5); }
}
/// Pictures from "learn" to ready.
pub const ALL: u32 = LEARN + WAIT;
pub struct Fx { bg: Vec<u16>, bu: Vec<u16>, bv: Vec<u16>, last: Vec<u8>, still: Vec<u8>, noise: f32, tick: f32, mask: Vec<u8>, ghosts: VecDeque<Ghost>, spare: Vec<Ghost>, since: f32, born: u32, pub on: bool, level: f32, pub share: f32, pub learn: u32, pub drawing: f32 }

/// Green, cyan, blue, violet, pink, orange, yellow and round again.
fn hue(i: u32) -> Rgb {
    const C: [Rgb; 7] = [[40, 255, 120], [30, 240, 255], [50, 120, 255], [150, 70, 255], [255, 50, 200], [255, 110, 50], [250, 240, 40]];
    let k = i % 49; mix(C[(k / 7) as usize], C[((k / 7 + 1) % 7) as usize], (k % 7) as f32 / 7.0)
}

/// The box around everything in a mask: left, right, top, bottom.
fn area(m: &[u8]) -> [usize; 4] {
    let mut a = [W as usize, 0, H as usize, 0];
    for (r, row) in m.chunks_exact(W as usize).enumerate() { if let Some(l) = row.iter().position(|v| *v >= 8) { let e = row.iter().rposition(|v| *v >= 8).unwrap() + 1; a = [a[0].min(l), a[1].max(e), a[2].min(r), r + 1]; } }
    if a[1] == 0 { [0; 4] } else { a }
}

impl Fx {
    pub fn new() -> Fx { Fx { bg: vec![0; N], bu: vec![0; N / 4], bv: vec![0; N / 4], last: vec![0; (BW * BH) as usize], still: vec![0; (BW * BH) as usize], noise: 2.0, tick: 0.0, mask: vec![0; N], ghosts: VecDeque::new(), spare: vec![], since: 0.0, born: 0, on: false, level: 0.0, share: 0.0, learn: LEARN, drawing: 0.0 } }
    pub fn mask(&self) -> &[u8] { &self.mask }
    pub fn copies(&self) -> usize { self.ghosts.len() }
    /// Forgets the room and learns it again.
    pub fn relearn(&mut self) { self.learn = LEARN + WAIT; self.spare.extend(self.ghosts.drain(..)); }

    /// Somebody who stands still leaves no copies.
    fn moved(&self) -> bool {
        let Some(g) = self.ghosts.back() else { return true };
        let (mut off, mut all) = (0u32, 1u32);
        for r in (0..H).step_by(4) { for x in (0..W).step_by(4) {
            let (p, q) = (self.mask[(r * W + x) as usize] > 127, g.px[(r * W + x) as usize][1] > 127);
            off += (p != q) as u32; all += p as u32;
        } }
        off * 100 > all * 14
    }

    /// One picture from the camera: `y` is 320x170, `u` and `v` are 160x85.
    pub fn step(&mut self, y: &[u8], u: &[u8], v: &[u8], dt: f32, cv: &mut Canvas) {
        let (w, bw, bh) = (W as usize, BW as usize, BH as usize);
        let learning = self.learn > 0;
        if learning {
            let first = self.learn >= LEARN;
            let mix = |b: &mut [u16], n: &[u8]| for (b, n) in b.iter_mut().zip(n) { let t = (*n as i32) << 7; *b = if first { t } else { *b as i32 + ((t - *b as i32) >> 2) } as u16; };
            mix(&mut self.bg, y); mix(&mut self.bu, u); mix(&mut self.bv, v);
            self.mask.fill(0); self.learn -= 1; self.share = 0.0;
        }
        let (dx, dy) = if self.learn > 0 { (0, 0) } else { self.shake(y) };
        let moved; let (y, u, v) = if (dx, dy) == (0, 0) { (y, u, v) } else {
            let slide = |s: &[u8], w: i32, h: i32, dx: i32, dy: i32| -> Vec<u8> { (0..h).flat_map(|r| { let o = ((r + dy).clamp(0, h - 1) * w) as usize; let s = &s[o..o + w as usize]; (0..w).map(move |x| s[(x + dx).clamp(0, w - 1) as usize]) }).collect() };
            moved = (slide(y, W, H, dx, dy), slide(u, W / 2, H / 2, dx / 2, dy / 2), slide(v, W / 2, H / 2, dx / 2, dy / 2)); (&moved.0[..], &moved.1[..], &moved.2[..])
        };
        self.tick += dt; let beat = self.tick > 0.048; if beat { self.tick = 0.0; }
        if self.learn == 0 && !learning { self.find(y, u, v, w, bw, bh, beat); }
        self.level = (self.level + if self.on { 0.12 } else { -0.08 }).clamp(0.0, 1.0);
        self.since += dt;
        for g in &mut self.ghosts { g.age += dt; }
        while self.ghosts.front().is_some_and(|g| g.age > LIFE) { self.spare.extend(self.ghosts.pop_front()); }
        if self.on && self.since >= EVERY && self.share > 0.002 && self.share < 0.97 && self.learn == 0 && self.moved() {
            let mut g = self.spare.pop().unwrap_or_else(|| Ghost { px: vec![[0; 2]; N], hue: BLACK, age: 0.0, area: [0; 4] });
            for ((p, y), m) in g.px.iter_mut().zip(y).zip(&self.mask) { *p = [*y, *m]; } (g.hue, g.age) = (hue(self.born), 0.0); g.area = area(&self.mask); self.born += 1; self.since = 0.0;
            self.ghosts.push_back(g);
            if self.ghosts.len() > KEEP { self.spare.extend(self.ghosts.pop_front()); }
        }
        let t = std::time::Instant::now(); self.draw(y, u, v, cv); self.drawing += t.elapsed().as_secs_f32() * 1000.0;
    }

    /// How far the picture sits from the remembered room, at most 3 pixels, judged by the room alone.
    fn shake(&self, y: &[u8]) -> (i32, i32) {
        let far = |dx: i32, dy: i32| -> u32 {
            let (mut s, mut n) = (0u32, 0u32);
            for r in (4..H - 4).step_by(5) { let mut x = 4 + r % 7; while x < W - 4 { let i = (r * W + x) as usize; if self.mask[i] < 20 { s += (y[((r + dy) * W + x + dx) as usize] as i32 - (self.bg[i] >> 7) as i32).unsigned_abs().min(40); n += 1; } x += 7; } }
            if n < 200 { u32::MAX } else { s * 64 / n }
        };
        let still = far(0, 0); if still == u32::MAX { return (0, 0); }
        let mut best = (still * 24 / 25, 0, 0);
        for _ in 0..3 {
            let (_, x, y) = best;
            for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] { let (dx, dy) = (x + a, y + b); let d = far(dx, dy); if d < best.0 { best = (d, dx, dy); } }
            if (best.1, best.2) == (x, y) { break; }
        }
        (best.1, best.2)
    }

    fn find(&mut self, y: &[u8], u: &[u8], v: &[u8], w: usize, bw: usize, bh: usize, beat: bool) {
        // The camera changes its brightness by itself. The room's own change is the middle of all
        // the ratios between now and the memory, so a moving thing does not pull it along.
        let mut n = [0u32; 256]; let mut all = 0;
        for i in (0..N).step_by(11) { let b = (self.bg[i] >> 7) as u32; if self.mask[i] < 20 && b > 24 && b < 235 && y[i] < 250 { n[(y[i] as u32 * 64 / b).min(255) as usize] += 1; all += 1; } }
        let (mut k, mut sum) = (0usize, 0); if all > 200 { while sum * 2 < all { sum += n[k]; k += 1; } } else { k = 65; }
        // finer: the mean of the ratios next to the middle one
        let (mut a, mut b) = (0u64, 1u64);
        for i in (0..N).step_by(11) { let g = (self.bg[i] >> 7) as u32; if self.mask[i] < 20 && g > 24 && g < 235 && y[i] < 250 { let q = (y[i] as u32 * 64 / g) as i32; if (q - k as i32 + 1).abs() <= 5 { a += y[i] as u64; b += g as u64; } } }
        let gain = if all > 500 && b > 2000 { (a as f32 / b as f32).clamp(0.9, 1.1) } else { 1.0 };
        // the whole memory follows, also behind the moving things, where it can't learn
        if (gain - 1.0).abs() > 0.004 {
            let k = (gain * 4096.0) as u32;
            for b in &mut self.bg { *b = ((*b as u32 * k) >> 12).min(255 << 7) as u16; }
            let k = k as i32;
            for m in [&mut self.bu, &mut self.bv] { for b in m.iter_mut() { *b = ((128 << 7) + (((*b as i32 - (128 << 7)) * k) >> 12)).clamp(0, 255 << 7) as u16; } }
        }

        // Shadows and thrown-back light change the room smoothly; a thing in front of it has edges.
        // `k` is how much brighter or darker a block is than remembered.
        let nb = bw * bh; let half = w / 2;
        // each block: k, what is left once that is taken out (another pattern, another colour),
        // its remembered brightness, its brightness now, the pattern part alone
        let mut stat = vec![[0f32; 5]; nb]; let part = bh.div_ceil(3);
        let (bg, bu, bv) = (&self.bg[..], &self.bu[..], &self.bv[..]);
        let work = |top: usize, out: &mut [[f32; 5]]| for (n, o5) in out.iter_mut().enumerate() {
            let (r, c) = (top + n / bw, n % bw); let (mut sy, mut sb) = (0i32, 0i32);
            for j in 0..4 { let o = (r * 4 + j) * w + c * 4; for (y, b) in y[o..o + 4].iter().zip(&bg[o..o + 4]) { sy += *y as i32; sb += (*b >> 7) as i32; } }
            let q = (sy + 128) as f32 / (sb + 128) as f32; let kq = (q * 256.0) as i32;
            let mut d = 0i32;
            for j in 0..4 { let o = (r * 4 + j) * w + c * 4; for p in o..o + 4 {
                let g = |p: usize| (bg[p.min(N - 1)] >> 7) as i32;
                let slope = (g(p + 1) - g(p.saturating_sub(1))).abs() + (g(p + w) - g(p.saturating_sub(w))).abs();
                d += ((y[p] as i32 - (g(p) * kq >> 8)).abs() - slope * 5 / 8).max(0);
            } }
            let (mut du, mut dv) = (0f32, 0f32);
            for j in 0..2 { let o = (r * 2 + j) * half + c * 2; for p in o..o + 2 { du += (u[p] as f32 - 128.0) - (bu[p] as f32 / 128.0 - 128.0) * q; dv += (v[p] as f32 - 128.0) - (bv[p] as f32 / 128.0 - 128.0) * q; } }
            let d = d as f32 / 16.0;
            *o5 = [q, d + ((du.abs() + dv.abs()) / 4.0 - 3.0).max(0.0) * 1.1, sb as f32 / 16.0, (sy / 16) as f32, d];
        };
        std::thread::scope(|t| { let mut c = stat.chunks_mut(part * bw).enumerate(); let first = c.next(); let work = &work; for (n, o) in c { t.spawn(move || { aside(); work(n * part, o) }); } if let Some((_, o)) = first { work(0, o); } });
        let col = |n: usize| -> Vec<f32> { stat.iter().map(|s| s[n]).collect() };
        let (k, fit, old) = (col(0), col(1), col(2));
        let mut spread = [0u32; 64];
        for (i, s) in stat.iter().enumerate() {
            spread[(s[4] * 4.0).min(63.0) as usize] += 1; let now = s[3] as u8;
            if beat { let moved = now.abs_diff(self.last[i]) as f32 > 4.0 + self.noise; self.still[i] = if moved { 0 } else { self.still[i].saturating_add(1) }; self.last[i] = now; }
        }
        // the grain of the picture: the quietest third of the blocks shows nothing else
        let (mut t, mut sum) = (0, 0); while sum * 3 < nb as u32 { sum += spread[t]; t += 1; }
        self.noise += (t as f32 / 4.0 - self.noise) * 0.1;
        let good = |i: usize| fit[i] < self.noise + 3.2 && k[i] > 0.4 && k[i] < 1.5;
        // The room grows from blocks that look as remembered, over smooth changes only.
        let mut room = vec![false; nb]; let mut todo: Vec<usize> = (0..nb).filter(|i| good(*i) && (k[*i] - 1.0).abs() * (old[*i] + 8.0) < 3.0 + 0.05 * old[*i]).collect();
        for i in &todo { room[*i] = true; }
        while let Some(i) = todo.pop() {
            let (r, c) = (i / bw, i % bw);
            for n in [(r > 0).then(|| i - bw), (r + 1 < bh).then(|| i + bw), (c > 0).then(|| i - 1), (c + 1 < bw).then(|| i + 1)].into_iter().flatten() {
                if !room[n] && good(n) && (k[n] - k[i]).abs() * (old[n].min(old[i]) + 8.0) < 2.5 + 0.045 * old[n] { room[n] = true; todo.push(n); }
            }
        }
        // specks out, then whole shapes: one that has not moved anywhere for a while is not moving
        let near = |m: &dyn Fn(usize) -> bool, i: usize| -> u32 { let (r, c) = (i / bw, i % bw); let mut s = 0; for a in r.saturating_sub(1)..(r + 2).min(bh) { for b in c.saturating_sub(1)..(c + 2).min(bw) { s += m(a * bw + b) as u32; } } s };
        let mut thing: Vec<bool> = (0..nb).map(|i| near(&|n| !room[n], i) >= 5).collect();
        let (mut tame, mut seen) = (vec![false; nb], vec![false; nb]);
        let mut parts: Vec<Vec<usize>> = vec![];
        for pass in [false, true] {
            seen.fill(false);
            for s in 0..nb {
                if seen[s] || thing[s] != pass { continue; }
                let (mut part, mut at, mut edge) = (vec![s], 0, false); seen[s] = true;
                while at < part.len() {
                    let i = part[at]; at += 1; let (r, c) = (i / bw, i % bw); edge |= r == 0 || c == 0 || r + 1 == bh || c + 1 == bw;
                    for n in [(r > 0).then(|| i - bw), (r + 1 < bh).then(|| i + bw), (c > 0).then(|| i - 1), (c + 1 < bw).then(|| i + 1)].into_iter().flatten() { if !seen[n] && thing[n] == pass { seen[n] = true; part.push(n); } }
                }
                if !pass { if !edge && part.len() < 24 { for i in part { thing[i] = true; } } continue; }
                let lively = part.iter().filter(|i| self.still[**i] < 9).count();
                if part.len() < 9 || lively * 25 < part.len() { let rest = part.iter().filter(|i| self.still[**i] > 40).count() * 10 > part.len() * 9; for i in part { thing[i] = false; tame[i] = rest; } } else { parts.push(part); }
            }
        }
        let big = parts.iter().map(Vec::len).max().unwrap_or(0);
        for p in &parts { if p.len() * 14 < big { for i in p { thing[*i] = false; } } }
        self.share = thing.iter().filter(|v| **v).count() as f32 / nb as f32;
        let mut raw = vec![0u8; N];
        for r in 0..H as usize { let br = (r / 4).min(bh - 1); for c in 0..bw {
            let i = br * bw + c; let n = near(&|n| thing[n], i); let full = 9 - 3 * ((br == 0 || br + 1 == bh) as u32) - 3 * ((c == 0 || c + 1 == bw) as u32) + ((br == 0 || br + 1 == bh) && (c == 0 || c + 1 == bw)) as u32;
            if n == 0 { continue; }
            if n == full { raw[r * w + c * 4..][..4].fill(255); continue; }
            // at the edge every pixel must differ itself, from the room as it is lit right here
            let (mut ks, mut kn) = (0f32, 0u32); for a in br.saturating_sub(2)..(br + 3).min(bh) { for b in c.saturating_sub(2)..(c + 3).min(bw) { let q = a * bw + b; if room[q] && !thing[q] { ks += k[q]; kn += 1; } } }
            let kq = if kn > 0 { (ks / kn as f32 * 256.0) as i32 } else { 256 };
            for x in c * 4..c * 4 + 4 {
                let (r0, r1, x0, x1) = (r.saturating_sub(1), (r + 1).min(H as usize - 1), x.saturating_sub(1), (x + 1).min(w - 1));
                let (mut d, mut m) = (0i32, 0i32); for a in r0..=r1 { for b in x0..=x1 { let p = a * w + b; d += y[p] as i32 - ((self.bg[p] >> 7) as i32 * kq >> 8); m += 1; } }
                let p = (r / 2) * half + x / 2; let e = (u[p] as i32 - (self.bu[p] >> 7) as i32).abs() + (v[p] as i32 - (self.bv[p] >> 7) as i32).abs();
                if (d.abs() / m + e * 3 / 4) as f32 > 7.0 + self.noise * 1.5 || (n >= 7 && thing[i]) { raw[r * w + x] = 255; }
            }
        } }
        // soft, smooth outline
        for r in 0..H as usize { for x in 0..w {
            let i = r * w + x;
            if r < 2 || x < 2 || r + 2 >= H as usize || x + 2 >= w { self.mask[i] = raw[i]; continue; }
            let s: u32 = [i - w * 2, i - w - 1, i - w, i - w + 1, i - 2, i - 1, i, i + 1, i + 2, i + w - 1, i + w, i + w + 1, i + w * 2].iter().map(|p| raw[*p] as u32).sum();
            self.mask[i] = ((s as i32 / 13 - 90) * 255 / 90).clamp(0, 255) as u8;
        } }
        let rate = |i: usize| -> i32 { if tame[i] { 3 } else if room[i] && !thing[i] { 6 } else { 15 } };
        for r in 0..H as usize { for x in 0..w { let i = r * w + x; let k = rate((r / 4).min(bh - 1) * bw + x / 4); if k < 15 { let (b, t) = (self.bg[i] as i32, (y[i] as i32) << 7); self.bg[i] = (b + ((t - b) >> k)) as u16; } } }
        for r in 0..H as usize / 2 { for x in 0..half { let i = r * half + x; let k = rate((r / 2).min(bh - 1) * bw + x / 2); if k < 15 { for (m, n) in [(&mut self.bu, u), (&mut self.bv, v)] { let (b, t) = (m[i] as i32, (n[i] as i32) << 7); m[i] = (b + ((t - b) >> k)) as u16; } } } }
    }

    /// Nothing of the effect is on the screen.
    pub fn calm(&self) -> bool { self.level <= 0.0 && self.learn == 0 }
    /// Only the picture, without looking for anything in it.
    pub fn plain(&self, y: &[u8], u: &[u8], v: &[u8], cv: &mut Canvas) { self.draw(y, u, v, cv); }
    /// Three cores draw a third of the picture each.
    fn draw(&self, y: &[u8], u: &[u8], v: &[u8], cv: &mut Canvas) {
        let part = (H as usize).div_ceil(3);
        std::thread::scope(|t| {
            let mut rest = cv.px.chunks_mut(part * W as usize).enumerate();
            let first = rest.next();
            for (k, px) in rest { t.spawn(move || { aside(); self.rows(y, u, v, k * part, px) }); }
            if let Some((_, px)) = first { self.rows(y, u, v, 0, px); }
        });
    }
    /// Rows from `top` on. From the front to the back, so what is hidden costs nothing: the person
    /// as they are, the copies from the newest to the oldest, the room.
    fn rows(&self, y: &[u8], u: &[u8], v: &[u8], top: usize, out: &mut [Rgb]) {
        let l = (self.level * 256.0) as i32; let w = W as usize; let n0 = top * w; let len = out.len(); let end = top + len / w;
        let rgb = |i: usize| -> [i32; 3] {
            let (x, r) = (i % w, i / w); let k = r / 2 * (w / 2) + x / 2;
            let (y, u, v) = (y[i] as i32, u[k] as i32 - 128, v[k] as i32 - 128);
            [y + (359 * v >> 8), y - ((88 * u + 183 * v) >> 8), y + (454 * u >> 8)].map(|c| c.clamp(0, 255))
        };
        if l == 0 { for (i, o) in out.iter_mut().enumerate() { *o = rgb(n0 + i).map(|c| c as u8); } return; }
        // the fourth number: how much of what lies behind still shows, 256 is all of it
        let mut sum = vec![[0u16, 0, 0, 256]; len];
        for (i, s) in sum.iter_mut().enumerate() { let a = self.mask[n0 + i] as i32 * l / 255; if a > 8 { let c = rgb(n0 + i); *s = [(c[0] * a) as u16, (c[1] * a) as u16, (c[2] * a) as u16, (256 - a) as u16]; } }
        for g in self.ghosts.iter().rev() {
            let fade = ((1.0 - g.age / LIFE).max(0.0).sqrt() * 257.0) as i32 * l >> 8;
            let h = g.hue.map(|c| c as i32); let [x0, x1, r0, r1] = g.area;
            // the colour for every brightness, worked out once
            let tint: [[u16; 3]; 64] = std::array::from_fn(|q| { let q = q as i32 * 4 + 2; let b = 96 + (q * 5 >> 3); h.map(|h| ((h * b >> 8) + (q >> 4)).min(255) as u16) });
            for r in r0.max(top)..r1.min(end) {
                let (o, e) = (r * w + x0, r * w + x1);
                for (s, [q, m]) in sum[o - n0..e - n0].iter_mut().zip(&g.px[o..e]) {
                    if *m < 8 || s[3] < 10 { continue; }
                    let a = ((*m as u32 * fade as u32 >> 8) * s[3] as u32 >> 8) as u16; let t = &tint[(*q >> 2) as usize];
                    s[0] += t[0] * a; s[1] += t[1] * a; s[2] += t[2] * a; s[3] -= a;
                }
            }
        }
        for (i, (o, s)) in out.iter_mut().zip(&sum).enumerate() {
            let n = s[3] as i32; let i = n0 + i;
            // the frozen world: darker, cold green
            let back = if n < 4 { [0; 3] } else { let c = rgb(i); let q = y[i] as i32; let cold = [q * 22 >> 8, q * 92 >> 8, q * 80 >> 8]; std::array::from_fn(|k| c[k] + ((cold[k] - c[k]) * l >> 8)) };
            *o = std::array::from_fn(|k| ((s[k] as i32 + back[k] * n) >> 8).min(255) as u8);
        }
    }
}
