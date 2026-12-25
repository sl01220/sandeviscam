//! The panel and finding devices, as Gh0st and the stock launcher name them.
use crate::gfx::*;
use std::os::fd::RawFd;
use std::time::{Duration, Instant};

pub fn env_paths(names: &[&str], rest: &[&str]) -> Vec<String> {
    names.iter().filter_map(|n| std::env::var(n).ok()).filter(|s| !s.is_empty()).chain(rest.iter().map(|s| s.to_string())).collect()
}
pub fn open(paths: &[String], flags: i32) -> Option<RawFd> {
    paths.iter().find_map(|p| {
        let c = std::ffi::CString::new(p.as_str()).ok()?;
        // SAFETY: a NUL-terminated path; the result is checked.
        let fd = unsafe { libc::open(c.as_ptr(), flags | libc::O_CLOEXEC) };
        (fd >= 0).then_some(fd)
    })
}

/// The panel's own thread: takes a picture, gives it back once all of it is out.
struct Direct { give: std::sync::mpsc::SyncSender<Vec<u16>>, back: std::sync::mpsc::Receiver<Vec<u16>>, spare: Option<Vec<u16>> }
impl Direct {
    fn open() -> Result<Direct, String> {
        let mut p = crate::drm::Panel::open(W as u32, H as u32)?;
        let (give, get) = std::sync::mpsc::sync_channel::<Vec<u16>>(1); let (done, back) = std::sync::mpsc::channel();
        std::thread::spawn(move || for px in get { if let Err(e) = p.show(&px, W as usize) { eprintln!("screen: {e}"); } if done.send(px).is_err() { return; } });
        Ok(Direct { give, back, spare: Some(vec![0; (W * H) as usize]) })
    }
    fn wait(&mut self) { if self.spare.is_none() { self.spare = self.back.recv().ok(); } }
}
impl Drop for Screen { fn drop(&mut self) { if let Some(d) = &mut self.direct { d.wait(); } } }

pub struct Screen { direct: Option<Direct>, fd: RawFd, stride: usize, off: (usize, usize), last: Vec<u16>, now: Vec<u16>, pub all: bool, mem: *mut u16, free_at: Instant, pub base: u64, pub bytes: u64 }
impl Screen {
    pub fn open() -> Result<Screen, String> {
        let fd = open(&env_paths(&["LV_LINUX_FBDEV_DEVICE", "APPLAUNCH_LINUX_FBDEV_DEVICE"], &["/dev/fb_lcd"]), libc::O_RDWR).ok_or("no screen")?;
        let (mut v, mut x) = ([0u32; 40], [0u8; 80]);
        // SAFETY: fb_var_screeninfo is 160 bytes, fb_fix_screeninfo at most 80.
        if unsafe { libc::ioctl(fd, 0x4600, v.as_mut_ptr()) != 0 || libc::ioctl(fd, 0x4602, x.as_mut_ptr()) != 0 } { return Err("can't read the screen's size".into()); }
        if v[6] != 16 || (v[0] as i32) < W || (v[1] as i32) < H { return Err(format!("needs a {W}x{H} 16-bit screen, this is {}x{} at {}", v[0], v[1], v[6])); }
        // line_length sits after id[16], smem_start (long), smem_len, type, type_aux, visual (u32), three u16
        let stride = u32::from_ne_bytes(x[48..52].try_into().unwrap()) as usize;
        let off = ((v[0] as usize - W as usize) / 2, (v[1] as usize - H as usize) / 2);
        let len = stride * v[1] as usize;
        // SAFETY: maps the screen's own memory, as long as the driver says it is.
        let mem = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if mem == libc::MAP_FAILED { return Err("can't map the screen".into()); }
        // the driver itself where it lets us, the framebuffer and a guess at its pace otherwise
        let direct = if std::env::var_os("SANDI_FB").is_some() { None } else { Direct::open().map_err(|e| eprintln!("screen: {e}, using the framebuffer")).ok() };
        Ok(Screen { direct, mem: mem.cast(), fd, stride, off, last: vec![0; (W * H) as usize], now: vec![0; (W * H) as usize], all: true, free_at: Instant::now(), base: FRAME_BASE, bytes: 0 })
    }
    /// Sends the rows that changed. `wait` returns once the panel is ready for more.
    pub fn show(&mut self, cv: &Canvas) -> bool {
        let w = W as usize;
        for (i, o) in self.now.iter_mut().enumerate() { *o = to565(cv.px[i]); }
        if let Some(d) = &mut self.direct {
            if !self.all && self.now == self.last { return false; }
            d.wait(); let Some(mut px) = d.spare.take() else { return false };
            px.copy_from_slice(&self.now); self.last.copy_from_slice(&self.now); self.all = false; self.bytes = px.len() as u64 * 2;
            return d.give.send(px).is_ok();
        }
        let same = |s: &Screen, y: usize| !s.all && s.last[y * w..(y + 1) * w] == s.now[y * w..(y + 1) * w];
        let (mut y, mut any) = (0, false);
        let (mut first, mut end) = (H as usize, 0);
        self.wait(0);
        while y < H as usize {
            if same(self, y) { y += 1; continue; }
            // SAFETY: the row lies inside the mapping: open() checked the size, off centres it.
            let row = unsafe { std::slice::from_raw_parts_mut(self.mem.add(((y + self.off.1) * self.stride + self.off.0 * 2) / 2), w) };
            row.copy_from_slice(&self.now[y * w..(y + 1) * w]);
            self.last[y * w..(y + 1) * w].copy_from_slice(&self.now[y * w..(y + 1) * w]);
            (first, end) = (first.min(y), y + 1);
            (any, y) = (true, y + 1);
        }
        self.all = false;
        // SAFETY: fd is ours. The driver only sees writes to its mapped memory, and without this it
        // waits 50 ms before it sends them.
        if any { unsafe { libc::fsync(self.fd); } }
        // The driver sends from the first changed row to the last, and does not say when it is done.
        // A full screen takes 24.8 ms on stock (measured). Drawing sooner would only waste frames.
        if any { self.free_at = Instant::now() + Duration::from_micros(self.base + FRAME_ROW * (end - first) as u64); }
        self.bytes = (end.max(first) - first) as u64 * W as u64 * 2;
        any
    }
    /// Sleeps until `lead` microseconds before the panel is free: the next picture is drawn while
    /// the last one is still on its way, and `show` waits out the rest.
    pub fn wait(&mut self, lead: u64) { if let Some(d) = &mut self.direct { if lead == 0 { d.wait(); } return; } std::thread::sleep(self.free_at.saturating_duration_since(Instant::now() + Duration::from_micros(lead))); }
}
/// With the camera running a full screen takes up to 28.5 ms (8 to get ready, 18 on the wire). Any
/// less and the driver falls behind until it copies a picture while the next one is drawn: tearing.
const FRAME_BASE: u64 = 7700;
const FRAME_ROW: u64 = 137;

