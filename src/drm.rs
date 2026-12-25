//! The panel through its DRM driver. Unlike the framebuffer this says when a picture is out:
//! the "dirty" call only returns once the whole picture went over the wire.
use crate::screen::{env_paths, open};
use std::os::fd::RawFd;

fn call<T>(fd: RawFd, nr: u64, v: &mut T) -> Result<(), String> {
    let req = (3u64 << 30) | ((std::mem::size_of::<T>() as u64) << 16) | (0x64 << 8) | nr;
    // SAFETY: T is the repr(C) struct of this call, its size is part of the number.
    if unsafe { libc::ioctl(fd, req as _, v as *mut T) } == 0 { Ok(()) } else { Err(format!("drm call {nr:x}: {}", std::io::Error::last_os_error())) }
}
#[repr(C)] #[derive(Default)] struct Res { fbs: u64, crtcs: u64, conns: u64, encs: u64, n: [u32; 4], lim: [u32; 4] }
#[repr(C)] #[derive(Default)] struct Conn { encs: u64, modes: u64, props: u64, vals: u64, n_modes: u32, n_props: u32, n_encs: u32, enc: u32, id: u32, rest: [u32; 7] }
#[repr(C)] #[derive(Default)] struct Crtc { conns: u64, n: u32, id: u32, fb: u32, x: u32, y: u32, gamma: u32, valid: u32, mode: [u32; 17] }
#[repr(C)] #[derive(Default)] struct Dumb { h: u32, w: u32, bpp: u32, flags: u32, handle: u32, pitch: u32, size: u64 }
#[repr(C)] #[derive(Default)] struct Map { handle: u32, pad: u32, off: u64 }
#[repr(C)] #[derive(Default)] struct Fb { id: u32, w: u32, h: u32, pitch: u32, bpp: u32, depth: u32, handle: u32 }
#[repr(C)] #[derive(Default)] struct Dirty { fb: u32, flags: u32, color: u32, n: u32, clips: u64 }

#[repr(C)] #[derive(Default)] struct Heap { len: u64, fd: u32, fd_flags: u32, flags: u64 }
#[repr(C)] #[derive(Default)] struct Prime { handle: u32, flags: u32, fd: i32 }

/// The order a picture is sent in. The panel repaints itself along its long side, 60 times a second.
/// Sent the usual way, row by row, every picture crosses that and shows a slanted break. In strips
/// along the repaint, at nearly its speed, the two run side by side and seldom meet.
#[derive(Clone, Copy, PartialEq)] pub enum Order { Whole, Right }
const STRIPS: usize = 10;

pub struct Panel { fd: RawFd, fb: u32, pub pitch: usize, mem: *mut u8, shared: Option<RawFd>, pub order: Order }
// SAFETY: the mapping belongs to the panel alone and moves with it.
unsafe impl Send for Panel {}
impl Panel {
    pub fn open(w: u32, h: u32) -> Result<Panel, String> {
        let fd = open(&env_paths(&[], &["/dev/dri/cardputer-zero-internal"]), libc::O_RDWR).ok_or("no drm device")?;
        let p = Panel::setup(fd, w, h);
        // SAFETY: fd is ours and nothing else uses it when setup failed.
        if p.is_err() { unsafe { libc::close(fd); } }
        p
    }
    fn setup(fd: RawFd, w: u32, h: u32) -> Result<Panel, String> {
        let (mut crtcs, mut conns) = ([0u32; 4], [0u32; 4]);
        let mut r = Res { crtcs: crtcs.as_mut_ptr() as u64, conns: conns.as_mut_ptr() as u64, n: [0, 4, 4, 0], ..Default::default() };
        call(fd, 0xa0, &mut r)?;
        if r.n[1] != 1 || r.n[2] != 1 { return Err("not the built-in panel".into()); }
        let mut modes = [[0u32; 17]; 8];
        let mut c = Conn { id: conns[0], modes: modes.as_mut_ptr() as u64, n_modes: 8, ..Default::default() };
        call(fd, 0xa7, &mut c)?;
        // struct drm_mode_modeinfo: clock u32, then hdisplay u16 ... vdisplay u16 at byte 14
        let (mw, mh) = (modes[0][1] & 0xffff, modes[0][3] >> 16);
        if c.n_modes == 0 || c.n_modes > 8 || (mw, mh) != (w, h) { return Err(format!("mode {mw}x{mh}")); }
        // Memory the processor may cache, shared with the driver: it reads its own kind at 13 MB/s only.
        let quick = if std::env::var_os("SANDI_SLOWMEM").is_some() { None } else { Panel::cached(fd, w * 2, (w * h * 2) as u64).map_err(|e| eprintln!("screen: {e}, using the driver's memory")).ok() };
        let mut d = Dumb { w, h, bpp: 16, ..Default::default() };
        if let Some((handle, _, _)) = quick { d.handle = handle; d.pitch = w * 2; } else { call(fd, 0xb2, &mut d)?; }
        let mut f = Fb { w, h, pitch: d.pitch, bpp: 16, depth: 16, handle: d.handle, ..Default::default() }; call(fd, 0xae, &mut f)?;
        let (mem, shared) = if let Some((_, buf, mem)) = quick { (mem, Some(buf)) } else {
            let mut m = Map { handle: d.handle, ..Default::default() }; call(fd, 0xb3, &mut m)?;
            // SAFETY: maps the buffer just made, with the size the driver gave.
            let mem = unsafe { libc::mmap(std::ptr::null_mut(), d.size as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, m.off as _) };
            if mem == libc::MAP_FAILED { return Err("can't map".into()); }
            (mem.cast(), None)
        };
        let mut s = Crtc { conns: conns.as_ptr() as u64, n: 1, id: crtcs[0], fb: f.id, valid: 1, mode: modes[0], ..Default::default() };
        call(fd, 0xa2, &mut s)?;
        Ok(Panel { fd, fb: f.id, pitch: d.pitch as usize, mem, shared, order: Order::Right })
    }
    fn cached(fd: RawFd, _pitch: u32, len: u64) -> Result<(u32, RawFd, *mut u8), String> {
        let heap = open(&env_paths(&[], &["/dev/dma_heap/linux,cma", "/dev/dma_heap/vidbuf_cached", "/dev/dma_heap/reserved"]), libc::O_RDWR).ok_or("no shared memory")?;
        let mut a = Heap { len: len.next_multiple_of(4096), fd_flags: (libc::O_RDWR | libc::O_CLOEXEC) as u32, ..Default::default() };
        // SAFETY: a is the repr(C) struct of DMA_HEAP_IOCTL_ALLOC; the heap is closed once.
        let ok = unsafe { let r = libc::ioctl(heap, 0xc018_4800u32 as _, &mut a as *mut Heap); libc::close(heap); r };
        if ok != 0 { return Err("no shared memory to spare".into()); }
        let mut p = Prime { fd: a.fd as i32, ..Default::default() }; call(fd, 0x2e, &mut p)?;
        // SAFETY: maps the buffer just made, with its own size.
        let mem = unsafe { libc::mmap(std::ptr::null_mut(), a.len as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, a.fd as i32, 0) };
        if mem == libc::MAP_FAILED { return Err("can't map shared memory".into()); }
        Ok((p.handle, a.fd as i32, mem.cast()))
    }
    fn sync(&self, flags: u64) { if let Some(b) = self.shared { let f = flags;
        // SAFETY: b is our buffer, the call reads one u64.
        unsafe { libc::ioctl(b, 0x4008_6200u32 as _, &f as *const u64); } } }
    /// Sends only the columns from x0 to x1 of what is in the buffer.
    pub fn strip(&mut self, x0: usize, x1: usize, h: usize) -> Result<(), String> {
        let clip = [x0 as u16, 0, x1 as u16, h as u16];
        call(self.fd, 0xb1, &mut Dirty { fb: self.fb, n: 1, clips: clip.as_ptr() as u64, ..Default::default() })
    }
    /// Shows a picture; back when all of it is on the panel.
    pub fn show(&mut self, px: &[u16], w: usize) -> Result<(), String> {
        self.sync(2); // start writing
        for (y, row) in px.chunks_exact(w).enumerate() {
            // SAFETY: the buffer has a row of `pitch` bytes for each row of the mode.
            unsafe { std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), self.mem.add(y * self.pitch), w * 2); }
        }
        self.sync(2 | 4); // done
        let (h, n) = (px.len() / w, STRIPS); let cut = |k: usize| k * w / n;
        match self.order {
            Order::Whole => call(self.fd, 0xb1, &mut Dirty { fb: self.fb, ..Default::default() }),
            Order::Right => (0..n).rev().try_for_each(|k| self.strip(cut(k), cut(k + 1), h)),
        }
    }
}
