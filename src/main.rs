//! Sandevistan, first test: camera, ghosts, speed.
//!     sandevistan                 on the device: stand it up; OK learns the room; then OK slows time, OK again catches up with now; R starts over, Esc quits
//!     sandevistan --sim IN OUT    320x180 yuv420p in, 320x170 rgb24 out
#[allow(dead_code)] mod gfx;
#[allow(dead_code)] mod screen;
mod drm;
mod ui;
mod fx;
use fx::*; use gfx::*; use screen::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const FRAME: usize = 320 * 180 * 3 / 2;
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn on_signal(_: i32) { STOP.store(true, Ordering::Relaxed); }

/// 180 rows from the camera, the middle 170 used (from an even row).
fn cut(b: &[u8]) -> (&[u8], &[u8], &[u8]) { (&b[320 * 4..][..320 * 170], &b[57600 + 160 * 2..][..160 * 85], &b[72000 + 160 * 2..][..160 * 85]) }

fn sim(i: &str, o: &str) {
    let (d, mut out) = (std::fs::read(i).unwrap(), std::io::BufWriter::new(std::fs::File::create(o).unwrap()));
    let (mut f, mut cv, t) = (Fx::new(), Canvas::new(), Instant::now());
    let mut spent = 0.0; let rate: f32 = std::env::var("FPS").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0); let mut masks = std::io::BufWriter::new(std::fs::File::create(format!("{o}.mask")).unwrap());
    for (n, b) in d.chunks_exact(FRAME).enumerate() { f.on = n > 30; let t = Instant::now(); let (y, u, v) = cut(b); f.step(y, u, v, 1.0 / rate, &mut cv); spent += t.elapsed().as_secs_f32() * 1000.0; out.write_all(cv.px.as_flattened()).unwrap(); masks.write_all(f.mask()).unwrap(); }
    print!("({:.1} ms of it painting) ", f.drawing / (d.len() / FRAME) as f32);
    println!("{} frames, drawing {:.2} ms, all {:.2} ms each", d.len() / FRAME, spent / (d.len() / FRAME) as f32, t.elapsed().as_secs_f32() * 1000.0 / (d.len() / FRAME) as f32);
}

fn wire() -> u64 { std::fs::read_to_string("/sys/bus/spi/devices/spi0.0/statistics/bytes_tx").ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0) }
/// Is a picture really out when the DRM driver says so?
fn drm_test() {
    let mut p = match drm::Panel::open(W as u32, H as u32) { Ok(p) => p, Err(e) => { println!("drm: {e}"); return; } };
    p.order = drm::Order::Whole;
    let mut px = vec![0u16; (W * H) as usize]; let (mut ms, mut early) = (vec![], 0);
    for n in 0..100u32 {
        for (i, o) in px.iter_mut().enumerate() { *o = (i as u32 + n * 977) as u16; }
        let (b, t) = (wire(), Instant::now());
        if let Err(e) = p.show(&px, W as usize) { println!("{e}"); return; }
        ms.push(t.elapsed().as_secs_f32() * 1000.0); let sent = wire() - b; if sent < 108_800 { early += 1; }
        std::thread::sleep(Duration::from_millis(2)); if wire() - b != sent { early += 1; }
    }
    for (name, o) in [("strips from the right", drm::Order::Right), ("whole", drm::Order::Whole)] {
        p.order = o; let mut all = vec![];
        for _ in 0..40 { let t = Instant::now(); let _ = p.show(&px, W as usize); all.push(t.elapsed().as_secs_f32() * 1000.0); }
        all.sort_by(f32::total_cmp); println!("{name}: middle {:.1}, slowest {:.1} ms", all[20], all[39]);
    }
    ms.sort_by(f32::total_cmp); println!("drm: {early} of 100 came back early; quickest {:.1}, middle {:.1}, slowest {:.1} ms", ms[0], ms[50], ms[99]);
}
/// Every page of the interface over a scene, as pictures.
fn ui_test(path: &str, to: &str) {
    use ui::{Page::*, View}; let ui = ui::Ui::load(); let d = std::fs::read(path).unwrap(); let (mut f, mut cv) = (Fx::new(), Canvas::new());
    let save = |cv: &Canvas, n: &str| { let mut o = b"P6 320 170 255\n".to_vec(); o.extend(cv.px.iter().flatten()); std::fs::write(format!("{to}{n}.ppm"), o).unwrap(); };
 ui.sorry(&mut cv, "NO CAMERA", "Is another app using it?"); save(&cv, "9");
    let mut plain = Canvas::new();
    for (n, b) in d.chunks_exact(FRAME).enumerate().take(150) { let (y, u, v) = cut(b); f.on = n > 60; f.step(y, u, v, 1.0 / 67.0, &mut cv); if n == 45 { plain.px.copy_from_slice(&cv.px); } }
    for (n, t, l) in [("a", 0.1, None), ("b", 0.25, None), ("c", 0.4, None), ("d", 0.55, None), ("e", 0.8, None), ("f", 2.0, None), ("g", 2.6, Some(0.1)), ("h", 2.72, Some(0.22)), ("i", 2.82, Some(0.32)), ("j", 2.95, Some(0.45))] {
        let mut o = Canvas::new(); o.px.copy_from_slice(&plain.px); let t0 = Instant::now(); ui.intro(&mut o, t, l, "Starting the camera"); println!("start {n}: {:.2} ms", t0.elapsed().as_secs_f32() * 1000.0); save(&o, n);
    }
    for (n, page, t, left, done, used, speed) in [("1", Look, 1.0, 0, 0.0, 0.0, 1.0), ("2", Leave, 1.0, 2, 0.45, 0.0, 1.0), ("3", Live, 1.0, 0, 0.0, 0.0, 1.0), ("4", Live, 9.0, 0, 0.0, 0.0, 1.0), ("5", Slow, 0.1, 0, 0.0, 0.02, 0.35), ("6", Slow, 1.0, 0, 0.0, 0.1, 0.35), ("7", Slow, 6.0, 0, 0.0, 0.6, 0.35), ("8", Fast, 1.0, 0, 0.0, 0.3, 6.0)] {
        let mut o = Canvas::new(); o.px.copy_from_slice(if matches!(page, Slow | Fast) { &cv.px } else { &plain.px });
        let t0 = Instant::now(); ui.draw(&mut o, &View { page, t, left, done, used, speed }); println!("page {n}: {:.2} ms", t0.elapsed().as_secs_f32() * 1000.0); save(&o, n);
    }
}
/// A pretend camera: 67 pictures a second from a file, the empty room first, then the scene over and
/// over. The number of each picture is in its first and last rows, which are never shown.
fn feed(path: &str) {
    use std::io::Write;
    let d = std::fs::read(path).unwrap(); let all = d.len() / FRAME; let (t, mut out) = (Instant::now(), std::io::stdout().lock());
    for n in 0u32.. {
        let k = if n < 200 { 0 } else { 32 + (n as usize - 200) % (all - 32) };
        let mut f = d[k * FRAME..(k + 1) * FRAME].to_vec();
        f[..4].copy_from_slice(&n.to_le_bytes()); f[FRAME - 4..].copy_from_slice(&n.to_le_bytes());
        std::thread::sleep((t + Duration::from_micros(n as u64 * 14_925)).saturating_duration_since(Instant::now()));
        if out.write_all(&f).is_err() { return; }
    }
}
/// The number of a pretend camera's picture, None if its two ends belong to different ones.
fn whole(b: &[u8]) -> Option<u32> { let a = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()); (a(0) == a(FRAME - 4)).then_some(a(0)) }

/// Shows 150 pictures at full pace and asks the SPI driver whether each one was on its way out
/// before the next one was drawn: old pace, then the pace in use.
fn panel() {
    let mut sc = Screen::open().unwrap(); let mut cv = Canvas::new(); let base = sc.base;
    let bytes = || std::fs::read_to_string("/sys/bus/spi/devices/spi0.0/statistics/bytes_tx").ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    for b in [1500, base] {
        std::thread::sleep(Duration::from_millis(100)); sc.base = b; sc.all = true;
        let (b0, t, mut late, mut worst) = (bytes(), Instant::now(), 0, 0f32);
        for n in 0..150u64 {
            for (i, p) in cv.px.iter_mut().enumerate() { *p = [((i as u64 + n * 40) % 256) as u8, (n * 60 % 256) as u8, (i as u64 / 320 + n * 9) as u8]; }
            sc.wait(0); let sent = bytes() - b0; let lag = (n * 108_811).saturating_sub(sent) as f32 / 108_811.0;
            if lag > 0.0 { late += 1; } worst = worst.max(lag); sc.show(&cv);
        }
        println!("pause {b}: {:.1} pictures a second, {late} of 150 drawn too early, up to {worst:.1} pictures behind", 150.0 / t.elapsed().as_secs_f32());
    }
}

/// While time runs slowly the camera's pictures wait in a file: a ring of this many.
const RING: u32 = 1500;
/// Slow motion: about a third of the real speed.
const SLOW: f32 = 0.35;
/// How long the shutter stays open, in microseconds: short enough for 67 pictures a second.
const SHUTTER: f32 = 12000.0;

struct Slot { newest: Vec<u8>, seen: u32, gone: bool, keep: bool, kept: u32, rate: f32 }
/// rpicam-vid loads 250 MB of windows, film formats and picture recognition it does not need here:
/// 6.6 s from the card instead of 1.8. Off when this rpicam-vid does not know how to leave them out.
static LEAN: AtomicBool = AtomicBool::new(true);
/// rpicam-vid, the thread that keeps its newest picture, and the file for slow motion.
struct Cam { kid: std::process::Child, slot: Arc<(Mutex<Slot>, Condvar)>, seen: u32, ring: Arc<std::fs::File> }
impl Cam {
    /// `fixed`: exposure, gain and colours stay as they are, so the room keeps its brightness.
    fn start(meta: &str, fixed: Option<&[f32; 4]>) -> std::io::Result<Cam> {
        use std::os::unix::fs::{FileExt, OpenOptionsExt};
        use std::process::{Command, Stdio};
        // no name on the disk: the pictures are gone when the app is, however it ends
        let dir = std::env::var("HOME").unwrap_or("/tmp".into()) + "/.cache"; let _ = std::fs::create_dir_all(&dir);
        let path = format!("{dir}/sandeviscam-{}", std::process::id());
        let ring = Arc::new(std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).mode(0o600).open(&path)?);
        std::fs::remove_file(&path)?;
        let mut c = Command::new("rpicam-vid");
        c.args(["-n", "-t", "0", "--mode", "1640:1232:10:P", "--width", "320", "--height", "180", "--codec", "yuv420", "--flush", "--hflip", "--vflip", "-o", "-"]);
        match fixed {
            Some(f) => { c.args(["--framerate", "80", "--shutter", &format!("{SHUTTER:.0}"), "--gain", &format!("{:.3}", (f[0] * f[1] / SHUTTER).clamp(1.0, 14.0)), "--awbgains", &format!("{},{}", f[2], f[3])]); }
            None => { c.args(["--framerate", "40", "--metadata", meta, "--metadata-format", "txt"]); }
        }
        let none = format!("{dir}/sandeviscam-none"); // an empty folder to find them in
        if LEAN.load(Ordering::Relaxed) && std::fs::create_dir_all(&none).is_ok() { c.args(["--preview-libs", &none, "--encoder-libs", &none, "--post-process-libs", &none]); }
        if let Ok(f) = std::env::var("SANDI_FEED") { c = Command::new(std::env::current_exe()?); c.args(["--feed", &f]); }
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        // The camera goes first when the processor is full: drawing steps back (nice is per thread
        // on Linux and passed on), so the camera is started by a thread from before that.
        static START: std::sync::OnceLock<Mutex<(std::sync::mpsc::Sender<Command>, std::sync::mpsc::Receiver<std::io::Result<std::process::Child>>)>> = std::sync::OnceLock::new();
        let start = START.get_or_init(|| {
            let (a, get) = std::sync::mpsc::channel::<Command>(); let (put, b) = std::sync::mpsc::channel();
            std::thread::spawn(move || for mut c in get { if put.send(c.spawn()).is_err() { return; } });
            Mutex::new((a, b))
        }).lock().unwrap();
        let gone = || std::io::Error::other("no starter"); start.0.send(c).map_err(|_| gone())?;
        let mut kid = start.1.recv().map_err(|_| gone())??;
        let slot = Arc::new((Mutex::new(Slot { newest: vec![0u8; FRAME], seen: 0, gone: false, keep: false, kept: 0, rate: 60.0 }), Condvar::new()));
        let (mut pipe, put) = (kid.stdout.take().unwrap(), slot.clone());
        // reading and writing apart, so a slow disk never makes the camera wait
        let (send, recv) = std::sync::mpsc::sync_channel::<Vec<u8>>(24);
        let (back, spare) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let (mut b, mut t) = (vec![0u8; FRAME], Instant::now());
            loop {
                let ok = pipe.read_exact(&mut b).is_ok();
                let mut g = put.0.lock().unwrap();
                if !ok { g.gone = true; put.1.notify_one(); return; }
                let dt = t.elapsed().as_secs_f32(); t = Instant::now(); g.rate += (1.0 / dt.clamp(0.005, 0.2) - g.rate) * 0.03;
                let copy = g.keep.then(|| { let mut c = spare.try_recv().unwrap_or_else(|_| vec![0u8; FRAME]); c.copy_from_slice(&b); c });
                std::mem::swap(&mut g.newest, &mut b); g.seen += 1; put.1.notify_one(); drop(g);
                if let Some(c) = copy { let _ = send.send(c); }
            }
        });
        let (file, put) = (ring.clone(), slot.clone());
        std::thread::spawn(move || for c in recv {
            let n = put.0.lock().unwrap().kept;
            let _ = file.write_all_at(&c, (n % RING) as u64 * FRAME as u64);
            put.0.lock().unwrap().kept = n + 1; let _ = back.send(c);
        });
        Ok(Cam { kid, slot, seen: 0, ring })
    }
    /// The next picture that has not been shown, or None after a tenth of a second. Err: no camera.
    fn newest(&mut self, buf: &mut Vec<u8>, wait: u64) -> Result<Option<u32>, ()> {
        let seen = self.seen;
        let (mut g, _) = self.slot.1.wait_timeout_while(self.slot.0.lock().unwrap(), Duration::from_millis(wait), |g| g.seen == seen && !g.gone).unwrap();
        if g.gone { return Err(()); }
        if g.seen == seen { return Ok(None); }
        let n = g.seen - seen; self.seen = g.seen; std::mem::swap(&mut g.newest, buf); Ok(Some(n))
    }
    fn read(&self, n: u32, buf: &mut [u8]) { use std::os::unix::fs::FileExt; let _ = self.ring.read_exact_at(buf, (n % RING) as u64 * FRAME as u64); }
    fn stop(&mut self) { let _ = self.kid.kill(); let _ = self.kid.wait(); }
}

/// Where the show is on the recording: `pos` pictures in, running at `speed` times real time.
struct Play { pos: f32, speed: f32, fast: bool }
impl Play {
    /// One step of `dt` seconds. `behind`: pictures between the show and now.
    fn step(&mut self, dt: f32, rate: f32, behind: f32) {
        let late = behind / rate;
        // far behind it races, and brakes gently into the present
        let want = if self.fast { (1.0 + late * 2.2).min(7.0) } else { SLOW };
        self.speed += (want - self.speed) * (dt * if self.fast { 5.0 } else { 7.0 }).min(1.0);
        self.pos += self.speed * dt * rate;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [a, i, o] = &args[..] && a == "--sim" { return sim(i, o); }
    if args.first().is_some_and(|a| a == "--panel") { return panel(); }
    if args.first().is_some_and(|a| a == "--drm") { return drm_test(); }
    if let [a, f] = &args[..] && a == "--feed" { return feed(f); }
    if let [a, i, o] = &args[..] && a == "--ui" { return ui_test(i, o); }
    // SAFETY: the handler only sets a flag.
    unsafe { for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { libc::signal(s, on_signal as *const () as usize); } }
    let mut sc = match Screen::open() { Ok(s) => s, Err(e) => { eprintln!("sandeviscam: {e}"); std::process::exit(1) } };
    let kb = open(&env_paths(&["LV_LINUX_KEYBOARD_DEVICE", "APPLAUNCH_LINUX_KEYBOARD_DEVICE"], &["/dev/input/cardputer-zero-internal", "/dev/input/by-path/platform-3f804000.i2c-event"]), libc::O_RDONLY | libc::O_NONBLOCK).unwrap_or(-1);
    let (ui, mut cv, mut out, mut f) = (ui::Ui::load(), Canvas::new(), Canvas::new(), Fx::new());
    // the start is on the screen until the camera gives pictures; then `gone` counts its way out
    let (mut intro, mut gone, mut words) = (Some(Instant::now()), None::<Instant>, "Starting the camera");
    ui.intro(&mut out, 0.0, None, words); sc.show(&out);
    // what the camera chose by itself, read from a pipe so nothing piles up
    let meta = format!("{}/sandeviscam-{}", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()), std::process::id());
    let c = std::ffi::CString::new(meta.as_str()).unwrap();
    // SAFETY: a NUL-terminated path. Opened for both, so neither side waits for the other.
    let pipe = unsafe { libc::mkfifo(c.as_ptr(), 0o600); libc::open(c.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
    let chose = Arc::new(Mutex::new([0f32; 4]));
    if pipe >= 0 {
        use std::io::BufRead; use std::os::fd::FromRawFd;
        // SAFETY: the descriptor is ours and used nowhere else.
        let (r, c) = (std::io::BufReader::new(unsafe { std::fs::File::from_raw_fd(pipe) }), chose.clone());
        std::thread::spawn(move || for l in r.lines().map_while(Result::ok) {
            let Some((k, v)) = l.split_once('=') else { continue };
            let n: Vec<f32> = v.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|x| x.parse().ok()).collect();
            let mut c = c.lock().unwrap();
            match (k.trim(), &n[..]) { ("ExposureTime", [a, ..]) => c[0] = *a, ("AnalogueGain", [a, ..]) => c[1] = *a, ("ColourGains", [a, b, ..]) => { c[2] = *a; c[3] = *b; } _ => {} }
        });
    }
    let mut cam: Option<Cam> = None;
    let mut waking = Some({ let meta = meta.clone(); std::thread::spawn(move || Cam::start(&meta, None)) });
    #[derive(PartialEq, Clone, Copy)] enum St { Look, Leave, Live, Slow }
    let mut st = St::Look;
    let mut play = Play { pos: 0.0, speed: 1.0, fast: false };
    // OK was pressed before the camera said how bright the room is: it counts once that is known
    let mut early_ok: Option<Instant> = None;
    let mut last_fixed: Option<[f32; 4]> = None;
    let mut lost = false; let mut smooth = (0u32, 0f32, 0f32, Instant::now());
    let (mut paged, mut since) = (ui::Page::Look, Instant::now());
    let mut rest = 0f32; // seconds since the last look at the room
    // the two pictures around `pos`; what is shown lies between them
    let (mut buf, mut a, mut b2, mut cur) = (vec![0u8; FRAME], Canvas::new(), Canvas::new(), 0u32);
    let check = std::env::var_os("SANDI_FEED").is_some(); let (mut torn, mut jumps, mut num, mut early, mut goal) = (0, 0, 0u32, 0, 0u64);
    let (mut shown, mut work, mut mark, mut before) = (0u32, 0f32, Instant::now(), Instant::now());
    while !STOP.load(Ordering::Relaxed) {
        let mut b = [0u8; 24 * 16];
        // SAFETY: reads into our buffer.
        let n = if kb >= 0 { unsafe { libc::read(kb, b.as_mut_ptr().cast(), b.len()) }.max(0) as usize } else { 0 };
        let (mut go, mut again) = (false, false);
        for e in b[..n].chunks_exact(24) { if e[16] == 1 && e[20] == 1 { match u16::from_ne_bytes([e[18], e[19]]) { 1 => STOP.store(true, Ordering::Relaxed), 28 | 57 => go = true, 19 => again = true, _ => {} } } }
        if st == St::Look && (go || early_ok.is_some()) {
            let known = chose.lock().unwrap().iter().all(|v| *v > 0.0) || std::env::var_os("SANDI_FEED").is_some();
            let since = *early_ok.get_or_insert_with(Instant::now);
            go = known || since.elapsed().as_secs() >= 6; if go { early_ok = None; }
        }
        if again && st != St::Look || go && st == St::Look {
            // R looks at the room afresh, OK takes it as it is now
            let look = st != St::Look;
            let c = *chose.lock().unwrap(); let fixed = (!look && c.iter().all(|v| *v > 0.0)).then_some(c);
            if fixed.is_some() { println!("fixed: {c:?}"); }
            last_fixed = fixed;
            // stopping one camera and starting the next takes a while: the start plays meanwhile
            let mut old = cam.take(); let meta = meta.clone();
            waking = Some(std::thread::spawn(move || { if let Some(o) = &mut old { o.stop(); } Cam::start(&meta, fixed.as_ref()) }));
            f = Fx::new(); if look { st = St::Look; } else { f.relearn(); st = St::Leave; }
            (intro, gone, words) = (Some(Instant::now()), None, "One moment"); before = Instant::now();
        } else if go && st == St::Live && let Some(cam) = &cam {
            { let mut g = cam.slot.0.lock().unwrap(); g.kept = 0; g.keep = true; }
            play = Play { pos: 0.0, speed: 1.0, fast: false }; cur = 0; a.px.copy_from_slice(&cv.px); b2.px.copy_from_slice(&cv.px); st = St::Slow; println!("slow");
        } else if go && st == St::Slow { play.fast = !play.fast; println!("{}", if play.fast { "fast" } else { "slow again" }); }

        let dt = before.elapsed().as_secs_f32().min(0.2);
        let t;
        if st == St::Slow && let Some(cam) = &cam {
            before = Instant::now(); t = before;
            let (kept, rate) = { let g = cam.slot.0.lock().unwrap(); if g.gone { lost = !STOP.load(Ordering::Relaxed); break; } (g.kept, g.rate) };
            let behind = kept as f32 - play.pos;
            if behind > RING as f32 - 200.0 { play.fast = true; } // the file is nearly full
            play.step(dt, rate, behind);
            play.pos = play.pos.min(kept as f32);
            let next = (play.pos as u32 + 1).min(kept);
            if next > cur {
                cam.read(next - 1, &mut buf);
                if check { match whole(&buf) { None => torn += 1, Some(n) => { if num > 0 && n != num + (next - cur) && cur > 0 { jumps += 1; } num = n; } } }
                let (y, u, v) = cut(&buf);
                f.on = true; std::mem::swap(&mut a, &mut b2); f.step(y, u, v, (next - cur) as f32 / rate, &mut b2); cur = next;
            }
            let k = if play.speed > 0.9 { 256 } else { ((play.pos + 1.0 - cur as f32).clamp(0.0, 1.0) * 256.0) as i32 };
            for ((o, p), q) in cv.px.iter_mut().zip(&a.px).zip(&b2.px) { for c in 0..3 { o[c] = (p[c] as i32 + ((q[c] as i32 - p[c] as i32) * k >> 8)) as u8; } }
            if play.fast && kept as f32 - play.pos < 4.0 { let mut g = cam.slot.0.lock().unwrap(); g.keep = false; st = St::Live; println!("back to now"); }
        } else {
            // a new camera is there as soon as its thread is done
            if waking.as_ref().is_some_and(|w| w.is_finished()) && let Some(w) = waking.take() {
                match w.join() { Ok(Ok(c)) => cam = Some(c), e => { eprintln!("sandeviscam: rpicam-vid: {:?}", e.map(|r| r.err())); lost = true; break; } }
            }
            // the start gets its time, even from a camera that is quick
            if let (Some(i), None) = (intro, gone) {
                let t = i.elapsed().as_secs_f32(); let (ready, dead) = cam.as_ref().map_or((false, false), |c| { let g = c.slot.0.lock().unwrap(); (g.seen > 0, g.gone) });
                if !ready || t < 1.3 {
                    if dead && LEAN.swap(false, Ordering::Relaxed) {
                        println!("camera again, with everything"); let mut old = cam.take(); let meta = meta.clone(); let c = last_fixed;
                        waking = Some(std::thread::spawn(move || { if let Some(o) = &mut old { o.stop(); } Cam::start(&meta, c.as_ref()) })); continue;
                    }
                    if dead { lost = !STOP.load(Ordering::Relaxed); break; }
                    ui.intro(&mut out, t, None, words); sc.show(&out); before = Instant::now();
                    if smooth.0 == 0 { smooth = (0, i.elapsed().as_secs_f32() * 1000.0, 0.0, i); } smooth.1 = smooth.1.max(smooth.3.elapsed().as_secs_f32() * 1000.0); smooth.0 += 1; smooth.3 = Instant::now(); std::thread::sleep(Duration::from_millis(4)); continue;
                }
                gone = Some(Instant::now());
            }
            let Some(cam) = &mut cam else { std::thread::sleep(Duration::from_millis(5)); continue };
            match cam.newest(&mut buf, 100) { Err(()) => { lost = !STOP.load(Ordering::Relaxed); break; } Ok(None) => continue, Ok(Some(_)) => {} }
            before = Instant::now(); t = before; if check && whole(&buf).is_none() { torn += 1; }
            let (y, u, v) = cut(&buf);
            if st == St::Look { f.learn = LEARN; }
            if st == St::Leave && f.learn == 0 { st = St::Live; }
            // while nothing happens the room is looked at a few times a second: a cool, quick live picture
            f.on = false; rest += dt;
            if st == St::Live && f.calm() && rest < 0.15 { f.plain(y, u, v, &mut cv); } else { f.step(y, u, v, rest, &mut cv); rest = 0.0; }
        }
        work += t.elapsed().as_secs_f32() * 1000.0;
        // the picture stays clean: slow motion goes on from it
        out.px.copy_from_slice(&cv.px);
        use ui::Page; let page = match st { St::Look if early_ok.is_some() => Page::Wait, St::Look => Page::Look, St::Leave => Page::Leave, St::Live => Page::Live, St::Slow if play.fast => Page::Fast, St::Slow => Page::Slow };
        if page != paged { paged = page; since = Instant::now(); }
        let used = if st == St::Slow && let Some(cam) = &cam { (cam.slot.0.lock().unwrap().kept as f32 - play.pos) / (RING as f32 - 200.0) } else { 0.0 };
        ui.draw(&mut out, &ui::View { page, t: since.elapsed().as_secs_f32(), left: f.learn.div_ceil(33), done: 1.0 - f.learn as f32 / fx::ALL as f32, used, speed: play.speed });
        if let (Some(i), Some(g)) = (intro, gone) {
            let l = g.elapsed().as_secs_f32();
            if l < 0.75 { ui.intro(&mut out, i.elapsed().as_secs_f32(), Some(l), words); } else { (intro, gone) = (None, None); since = Instant::now(); }
        }
        // was the picture before this one all the way out?
        if check { sc.wait(0); let b = wire(); if b < goal { early += 1; } goal = b; }
        let sent = sc.show(&out);
        if intro.is_some() { let g = smooth.3.elapsed().as_secs_f32() * 1000.0; smooth.0 += 1; smooth.2 = smooth.2.max(g); smooth.3 = Instant::now(); }
        else if smooth.0 > 0 { println!("start: {} pictures, longest standstill {:.0} ms coming in, {:.0} ms going out", smooth.0, smooth.1, smooth.2); smooth.0 = 0; } shown += 1; if check && sent { goal += sc.bytes; }
        let s = mark.elapsed().as_secs_f32();
        if s > 1.0 && let Some(cam) = &cam {
            let g = cam.slot.0.lock().unwrap(); let late = if st == St::Slow { (g.kept as f32 - play.pos) / g.rate } else { 0.0 };
            println!("{:.0} fps {:.0} ms state {} speed {:.2} behind {late:.1} s camera {:.0}/s moving {:.1}% copies {}", shown as f32 / s, work / shown as f32, st as u8, if st == St::Slow { play.speed } else { 1.0 }, g.rate, f.share * 100.0, f.copies()); drop(g);
            if check { println!("   torn from the camera {torn}, wrong order {jumps}, drawn while the panel was busy {early}"); }
            (shown, work, mark) = (0, 0.0, Instant::now());
        }
    }
    if let Some(w) = waking.take() && let Ok(Ok(c)) = w.join() { cam = Some(c); }
    if let Some(c) = &mut cam { c.stop(); } let _ = std::fs::remove_file(&meta);
    if lost {
        println!("the camera stopped"); ui.sorry(&mut out, "NO CAMERA", "Is another app using it?"); sc.show(&out);
        while !STOP.load(Ordering::Relaxed) {
            let mut b = [0u8; 24 * 16]; let mut p = libc::pollfd { fd: kb, events: libc::POLLIN, revents: 0 };
            // SAFETY: waits for a key, reads into our buffer.
            let n = unsafe { libc::poll(&mut p, 1, 1000); if kb >= 0 { libc::read(kb, b.as_mut_ptr().cast(), b.len()) } else { 0 } }.max(0) as usize;
            if b[..n].chunks_exact(24).any(|e| e[16] == 1 && e[20] == 1 && matches!(e[18], 1 | 28)) { break; }
        }
    }
    cv = Canvas::new(); sc.show(&cv);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Four seconds of slow motion, then back: it must never pass the present, and join it soon.
    #[test]
    fn joins_the_present() {
        let (mut p, rate, dt) = (Play { pos: 0.0, speed: 1.0, fast: false }, 66.7, 1.0 / 33.0);
        let (mut now, mut t) = (0f32, 0f32);
        while t < 4.0 { now += rate * dt; p.step(dt, rate, now - p.pos); assert!(p.pos <= now + 0.01); t += dt; }
        assert!((p.speed - SLOW).abs() < 0.01 && (now - p.pos) / rate > 2.2);
        p.fast = true; let mut last = 0f32; let mut top = 0f32;
        while now - p.pos >= 4.0 { now += rate * dt; p.step(dt, rate, now - p.pos); assert!(p.pos <= now, "passed the present"); last += dt; top = top.max(p.speed); assert!(last < 4.0); }
        println!("back after {last:.1} s, top speed {top:.1}, joins at {:.2}", p.speed);
        assert!(p.speed < 2.0);
    }
}
