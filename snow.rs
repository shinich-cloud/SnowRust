#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case)]
use std::{
    collections::HashMap,
    ffi::c_void,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};

mod art;
mod effects;
use effects::*;
mod physics;
mod ui;

use physics::*;
type H = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}
#[repr(C)]
struct Pt {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    h: H,
    m: u32,
    w: usize,
    l: isize,
    time: u32,
    pt: Pt,
    extra: u32,
}
#[repr(C)]
struct Bmi {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    comp: u32,
    img: u32,
    x: i32,
    y: i32,
    used: u32,
    imp: u32,
    colors: u32,
}
#[repr(C)]
struct Blend {
    op: u8,
    flags: u8,
    alpha: u8,
    format: u8,
}

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        p: H,
        m: H,
        i: H,
        l: H,
    ) -> H;
    fn RegisterHotKey(hwnd: H, id: i32, modifiers: u32, key: u32) -> i32;
    fn SetWindowRgn(hwnd: H, rgn: H, redraw: i32) -> i32;
    fn SetLayeredWindowAttributes(hwnd: H, key: u32, a: u8, flags: u32) -> i32;
    fn ShowWindow(h: H, c: i32) -> i32;
    fn SetWindowPos(h: H, after: isize, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    fn UpdateLayeredWindow(
        h: H,
        dst: H,
        pos: *const Pt,
        size: *const Pt,
        src: H,
        spos: *const Pt,
        key: u32,
        blend: *const Blend,
        f: u32,
    ) -> i32;
    fn MsgWaitForMultipleObjectsEx(
        count: u32,
        handles: *const H,
        timeout: u32,
        mask: u32,
        flags: u32,
    ) -> u32;
    fn PeekMessageW(m: *mut Msg, h: H, a: u32, b: u32, r: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn EnumWindows(f: extern "system" fn(H, isize) -> i32, l: isize) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn IsIconic(h: H) -> i32;
    fn IsZoomed(h: H) -> i32;
    fn IsWindow(h: H) -> i32;
    fn GetWindowLongW(h: H, i: i32) -> i32;
    fn GetWindowTextLengthW(h: H) -> i32;
    fn GetClassNameW(h: H, s: *mut u16, n: i32) -> i32;
    fn GetForegroundWindow() -> H;
    fn GetDpiForWindow(hwnd: H) -> u32;
    fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    fn GetClientRect(h: H, r: *mut Rect) -> i32;
    fn ClientToScreen(h: H, p: *mut Pt) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SystemParametersInfoW(a: u32, p: u32, v: *mut c_void, f: u32) -> i32;
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn SetProcessDPIAware() -> i32;
    fn SetWindowLongW(h: H, i: i32, v: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn DeleteDC(dc: H) -> i32;
    fn GetCurrentObject(dc: H, kind: u32) -> H;
    fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> H;
    fn CreateEllipticRgn(l: i32, t: i32, r: i32, b: i32) -> H;
    fn CombineRgn(dst: H, a: H, b: H, mode: i32) -> i32;
    fn CreateCompatibleDC(h: H) -> H;
    fn CreateDIBSection(dc: H, bmi: *const Bmi, u: u32, bits: *mut *mut u32, s: H, o: u32) -> H;
    fn SelectObject(dc: H, o: H) -> H;
    fn DeleteObject(o: H) -> i32;
}
unsafe fn DwmGetWindowAttribute(h: H, a: u32, v: *mut c_void, n: u32) -> i32 {
    type Query = unsafe extern "system" fn(H, u32, *mut c_void, u32) -> i32;
    static QUERY: std::sync::OnceLock<Option<Query>> = std::sync::OnceLock::new();
    let query = QUERY.get_or_init(|| {
        // Restrict lookup to the Windows system directory. Keep the module loaded.
        let module = LoadLibraryExW(wide("dwmapi.dll").as_ptr(), null_mut(), 0x800);
        if module.is_null() {
            return None;
        }
        let f = GetProcAddress(module, b"DwmGetWindowAttribute\0".as_ptr());
        if f.is_null() {
            None
        } else {
            Some(std::mem::transmute::<H, Query>(f))
        }
    });
    query.map_or(-1, |f| f(h, a, v, n))
}
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: H, flags: u32) -> H;
    fn GetProcAddress(module: H, name: *const u8) -> H;
    fn GetCurrentProcess() -> H;

    fn SetPriorityClass(p: H, c: u32) -> i32;
    fn CreateMutexW(a: H, own: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
}

const STEP: f32 = 4.0;
// Natural snowfall saturates at the local ridge height. Reserve extra
// headroom for packed snow when a figure falls onto a deep bank.
const MAXH: f32 = 34.0;
const MIN_SILL_Y: f32 = 0.;
const SLOPE: f32 = 1.3;
const FLAKES: usize = 300;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10000) as f32 / 10000.0
    }
}

struct Canvas {
    px: &'static mut [u32],
    w: i32,
    h: i32,
    dirty: Vec<Rect>,
}
impl Canvas {
    fn clear(&mut self) {
        for r in self.dirty.drain(..) {
            for y in r.t..r.b {
                let row = (y * self.w) as usize;
                self.px[row + r.l as usize..row + r.r as usize].fill(0);
            }
        }
    }
    // Unmarked pixels are already transparent. Avoid clearing the entire panel.
    fn mask(&mut self, clip: Rect) {
        for r in &self.dirty {
            let (left, right) = (r.l.max(clip.l), r.r.min(clip.r));
            if left >= right {
                continue;
            }
            for y in r.t.max(clip.t)..r.b.min(clip.b) {
                let row = (y * self.w) as usize;
                self.px[row + left as usize..row + right as usize].fill(0);
            }
        }
    }
    fn mark(&mut self, l: f32, t: f32, r: f32, b: f32) {
        let q = Rect {
            l: (l as i32 - 2).clamp(0, self.w),
            t: (t as i32 - 2).clamp(0, self.h),
            r: (r as i32 + 3).clamp(0, self.w),
            b: (b as i32 + 3).clamp(0, self.h),
        };
        self.dirty.push(q);
    }
    fn blend(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let p = &mut self.px[(y * self.w + x) as usize];
        if a >= 1.0 {
            *p = 0xff000000 | rgb;
            return;
        }
        let mix = |shift: u32, src: f32| {
            ((src * a + ((*p >> shift) & 255) as f32 * (1.0 - a)) as u32) << shift
        };
        *p = mix(24, 255.0)
            | mix(16, ((rgb >> 16) & 255) as f32)
            | mix(8, ((rgb >> 8) & 255) as f32)
            | mix(0, (rgb & 255) as f32);
    }
    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: u32, alpha: f32) {
        self.mark(cx - r, cy - r, cx + r, cy + r);
        for y in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
            for x in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                self.blend(x, y, rgb, (r - d + 0.5).min(1.0) * alpha);
            }
        }
    }
    #[allow(clippy::too_many_arguments)] // Endpoints, radii and color
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t0: f32, t1: f32, rgb: u32) {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()) as i32).max(1);
        for i in 0..=n {
            let k = i as f32 / n as f32;
            self.disc(
                x0 + (x1 - x0) * k,
                y0 + (y1 - y0) * k,
                t0 + (t1 - t0) * k,
                rgb,
                1.0,
            );
        }
    }
}

struct Surface {
    key: usize,
    l: f32,
    r: f32,
    y: f32,
    bottom: f32,
}
struct Flake {
    x: f32,
    y: f32,
    r: f32,
    p: f32,
    vx: f32,
    vy: f32,
}
struct Puff {
    size: f32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
}

struct Chunk {
    dx: f32,
    up: f32,
    radius: f32,
    drift: f32,
    kick: f32,
    delay: f32,
}
struct Mound {
    pieces: Vec<Chunk>,
    x: f32,
    on: usize,
    half: f32,
    high: f32,
    age: u32,
    #[cfg(test)]
    part_count: usize,
}
#[derive(Clone, Copy, Default)]
struct Ball {
    guided: Option<f32>,
    carried: u8,
    join: u8,
    lift: f32,
    slide: f32,
    id: u32,
    x: f32,
    y: f32,
    r: f32,
    vy: f32,
    level: u8,
    top: bool,
    under: u32,
    on: usize,
    style: u32,
    vx: f32,
    angle: f32,
    look_x: f32,
    look_y: f32,
}

extern "system" fn collect(h: H, l: isize) -> i32 {
    unsafe {
        (*(l as *mut Vec<H>)).push(h);
    }
    1
}
unsafe fn class_of(h: H) -> String {
    let mut s = [0u16; 64];
    let n = GetClassNameW(h, s.as_mut_ptr(), 64);
    String::from_utf16_lossy(&s[..n as usize])
}

unsafe fn scan(own: H, sw: f32, floor: f32) -> Vec<Surface> {
    let mut all: Vec<H> = Vec::new();
    EnumWindows(collect, &mut all as *mut _ as isize);
    let mut out = Vec::new();
    for h in all {
        if h == own || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            continue;
        }

        if GetWindowLongW(h, -20) & (0x80 | 0x20) != 0 || GetWindowTextLengthW(h) == 0 {
            continue;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, 14, &mut cloaked as *mut _ as *mut c_void, 4);
        let class = class_of(h);
        if cloaked != 0
            || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
            || is_popup_class(&class)
        {
            continue;
        }
        let mut r = Rect::default();
        if DwmGetWindowAttribute(h, 9, &mut r as *mut _ as *mut c_void, 16) != 0 || r.r - r.l < 100
        {
            continue;
        }
        out.push(Surface {
            key: h as usize,
            l: r.l as f32,
            r: r.r as f32,
            y: r.t as f32,
            bottom: r.b as f32,
        });
    }
    out.push(Surface {
        key: 0,
        l: 0.0,
        r: sw,
        y: floor,
        bottom: floor,
    });
    out
}

fn visible(s: &[Surface], i: usize, x: f32) -> bool {
    let y = s[i].y - 1.0;

    s[i].key == 0
        || (s[i].y > MIN_SILL_Y
            && !s[..i]
                .iter()
                .any(|w| x >= w.l && x < w.r && y >= w.y && y < w.bottom))
}
fn corner_drop(s: &Surface, x: f32, r: f32) -> f32 {
    if s.key == 0 || r < 1. {
        return 0.;
    }
    let d = (x + 0.5 - s.l).min(s.r - x - 0.5).clamp(0., r);
    r - (d * (2. * r - d)).sqrt()
}
fn len_of(s: &Surface) -> usize {
    ((s.r - s.l) / STEP) as usize + 1
}

fn hat(cv: &mut Canvas, x: f32, y: f32, r: f32, style: u32) {
    let top = y - r * 0.8;
    match style {
        0 => {
            for i in 0..8 {
                let k = i as f32 / 7.0;
                let half = r * (0.62 - 0.22 * k);
                cv.line(
                    x - half,
                    top - k * r * 0.7,
                    x + half,
                    top - k * r * 0.7,
                    r * 0.07,
                    r * 0.07,
                    0x8A949E,
                );
            }
            cv.line(
                x - r * 0.68,
                top + r * 0.04,
                x + r * 0.68,
                top + r * 0.04,
                r * 0.08,
                r * 0.08,
                0x626B75,
            );
        }
        1 => {
            for i in 0..10 {
                let k = i as f32 / 9.0;
                cv.line(
                    x - r * 0.42,
                    top - k * r * 0.8,
                    x + r * 0.42,
                    top - k * r * 0.8,
                    r * 0.07,
                    r * 0.07,
                    0x262626,
                );
            }
            cv.line(
                x - r * 0.8,
                top,
                x + r * 0.8,
                top,
                r * 0.1,
                r * 0.1,
                0x262626,
            );
            cv.line(
                x - r * 0.42,
                top - r * 0.18,
                x + r * 0.42,
                top - r * 0.18,
                r * 0.09,
                r * 0.09,
                0xC62828,
            );
        }
        2 => {
            cv.line(
                x,
                top - r * 0.1,
                x + r * 0.85,
                top - r * 0.75,
                r * 0.55,
                r * 0.08,
                0xD32F2F,
            );
            cv.line(
                x - r * 0.6,
                top,
                x + r * 0.6,
                top,
                r * 0.16,
                r * 0.16,
                0xFFFFFF,
            );
            cv.disc(x + r * 0.9, top - r * 0.75, r * 0.18, 0xFFFFFF, 1.0);
        }
        3 => {
            cv.line(
                x,
                top - r * 0.05,
                x,
                top - r * 0.4,
                r * 0.55,
                r * 0.3,
                0x1565C0,
            );
            cv.line(
                x - r * 0.55,
                top,
                x + r * 0.55,
                top,
                r * 0.14,
                r * 0.14,
                0x90CAF9,
            );
            cv.disc(x, top - r * 0.75, r * 0.22, 0xFFFFFF, 1.0);
        }
        _ => {
            let t = (r * 0.05).max(0.8);
            for d in [-0.4f32, 0.0, 0.4] {
                cv.line(
                    x + d * r * 0.5,
                    top,
                    x + d * r,
                    top - r * 0.55,
                    t,
                    t,
                    0x8B5A2B,
                );
            }
        }
    }
}

fn is_desktop(c: &str) -> bool {
    matches!(
        c,
        "#32769"
            | "Progman"
            | "WorkerW"
            | "XamlExplorerHostIslandWindow"
            | "Windows.UI.Core.CoreWindow"
    )
}

fn covers_screen(r: Rect, w: i32, h: i32) -> bool {
    // Allow a single physical pixel of rounding at fractional display scales.
    r.l <= 1 && r.t <= 1 && r.r >= w - 1 && r.b >= h - 1
}

fn fullscreen_bounds(frame: Rect, client: Option<Rect>, w: i32, h: i32, zoomed: bool) -> bool {
    if !covers_screen(frame, w, h) {
        return false;
    }
    // Browser players can retain WS_MAXIMIZE in fullscreen. A maximized
    // window's invisible resize borders alone must not count as video.
    !zoomed || client.is_some_and(|area| covers_screen(area, w, h))
}

unsafe fn client_bounds(hwnd: H) -> Option<Rect> {
    let mut r = Rect::default();
    let mut origin = Pt { x: 0, y: 0 };
    if GetClientRect(hwnd, &mut r) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
        return None;
    }
    Some(Rect {
        l: origin.x,
        t: origin.y,
        r: origin.x + r.r,
        b: origin.y + r.b,
    })
}

// Inspect the primary display in z-order. Fullscreen video may live in a
// separate, untitled window while a popup or another monitor has focus.
unsafe fn fullscreen_on_primary(w: i32, h: i32, own: [H; 3], windows: &mut Vec<H>) -> bool {
    windows.clear();
    EnumWindows(collect, windows as *mut Vec<H> as isize);
    for &hwnd in windows.iter() {
        if own.contains(&hwnd) || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            continue;
        }
        let mut bounds = Rect::default();
        if GetWindowRect(hwnd, &mut bounds) == 0 || !in_rect(&bounds, w as f32 / 2., h as f32 / 2.)
        {
            continue;
        }
        let ex = GetWindowLongW(hwnd, -20);
        if ex & 0x20 != 0 {
            continue;
        }
        let class = class_of(hwnd);
        if is_desktop(&class) || is_popup_class(&class) || class == "Shell_TrayWnd" {
            continue;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, 14, &mut cloaked as *mut _ as *mut c_void, 4);
        if cloaked != 0 {
            continue;
        }
        if covers_screen(bounds, w, h) {
            let mut visible = Rect::default();
            if DwmGetWindowAttribute(hwnd, 9, &mut visible as *mut _ as *mut c_void, 16) != 0 {
                visible = bounds;
            }
            let zoomed = IsZoomed(hwnd) != 0;
            if fullscreen_bounds(visible, client_bounds(hwnd), w, h, zoomed) {
                return true;
            }
        }
        // Small controls and floating tool windows should not unhide snow.
        if ex & 0x80 == 0 && bounds.r - bounds.l >= w / 2 && bounds.b - bounds.t >= h / 2 {
            return false;
        }
    }
    false
}

fn follow_window(a: &Surface, z: &Surface, balls: &mut [Ball], mounds: &mut [Mound]) {
    for b in balls.iter_mut().filter(|b| b.on == z.key) {
        b.x += z.l - a.l;
        b.y += z.y - a.y;
    }
    for m in mounds.iter_mut().filter(|m| m.on == z.key) {
        m.x += z.l - a.l;
    }
}
fn shifted(a: &Surface, b: &Surface) -> bool {
    a.l != b.l || a.r != b.r || a.y != b.y || a.bottom != b.bottom
}

fn relax(h: &mut [f32]) {
    for pass in 0..2 {
        for k in 1..h.len() {
            let i = if pass == 0 { k - 1 } else { h.len() - 1 - k };
            let d = h[i] - h[i + 1];
            if d.abs() > SLOPE {
                let m = (d.abs() - SLOPE) * 0.5 * d.signum();
                h[i] -= m;
                h[i + 1] += m;
            }
        }
    }
}
unsafe fn popups(own: H, sw: i32, sh: i32) -> Vec<Rect> {
    let mut all: Vec<H> = Vec::new();
    EnumWindows(collect, &mut all as *mut _ as isize);
    let mut out = Vec::new();
    for h in all {
        if h == own || IsWindowVisible(h) == 0 || GetWindowLongW(h, -20) & 0x20 != 0 {
            continue;
        }
        let class = class_of(h);
        let known = is_popup_class(&class);
        let loose = GetWindowLongW(h, -16) as u32 & 0x80000000 != 0
            && GetWindowLongW(h, -20) & 0x8 != 0
            && GetWindowTextLengthW(h) == 0;
        if (!known && !loose) || class.starts_with("Shell_") {
            continue;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, 14, &mut cloaked as *mut _ as *mut c_void, 4);
        let mut r = Rect::default();
        if cloaked != 0 || GetWindowRect(h, &mut r) == 0 {
            continue;
        }
        if r.r - r.l > 0 && r.r - r.l < sw * 6 / 10 && r.b - r.t > 0 && r.b - r.t < sh * 9 / 10 {
            out.push(r);
        }
    }
    out
}
fn is_popup_class(c: &str) -> bool {
    matches!(
        c,
        "#32768"
            | "tooltips_class32"
            | "Xaml_WindowedPopupClass"
            | "XamlExplorerHostIslandWindow"
            | "Windows.UI.Core.CoreWindow"
    )
}

fn group(links: &[(u32, u32)], id: u32) -> Vec<u32> {
    let mut root = id;
    for _ in 0..links.len() {
        match links.iter().find(|l| l.0 == root) {
            Some(&(_, u)) if u != 0 && links.iter().any(|l| l.0 == u) => root = u,
            _ => break,
        }
    }
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() {
        for l in links {
            if l.1 == out[i] && !out.contains(&l.0) {
                out.push(l.0);
            }
        }
        i += 1;
    }
    out
}

fn smooth(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    (0.5 * (2.0 * b
        + (c - a) * t
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
        + (3.0 * b - a - 3.0 * c + d) * t * t * t))
        .max(0.0)
}

const FALL_BREAK: f32 = 15.0;
const HIT_BREAK: f32 = 7.0;
fn hit_breaks(dvx: f32, dvy: f32) -> bool {
    dvx.abs() > HIT_BREAK || dvy.abs() > FALL_BREAK * 0.75
}

fn crush(a: &Ball, b: &Ball) -> bool {
    b.level >= 1
        && a.under != b.id
        && a.r >= 14.0
        && a.r > b.r * 1.12
        && a.y < b.y
        && (a.x - b.x).abs() < 0.56 * (a.r + b.r)
}
fn collapses(level: u8, r: f32, under: f32) -> bool {
    level >= 3 || (level >= 1 && r > 9.5 && r > under * 1.3)
}

fn burst(puffs: &mut Vec<Puff>, rng: &mut Rng, x: f32, y: f32, r: f32, vx: f32) {
    for i in 0..(r * 1.9) as usize + 8 {
        let a = rng.f() * std::f32::consts::TAU;
        let chunky = i < 13 && r >= 6.;
        let v = if chunky {
            0.22 + rng.f() * 1.8
        } else {
            0.65 + rng.f() * 3.5
        };
        puffs.push(Puff {
            size: if chunky {
                r * (0.24 + 0.16 * rng.f())
            } else {
                0.65 + rng.f() * 1.2
            },
            x: x + a.cos() * r * 0.74 * rng.f(),
            y: y + a.sin() * r * 0.6 * rng.f(),
            vx: a.cos() * v + vx * 0.25,
            vy: a.sin() * v - if chunky { 0.64 } else { 1.65 },
            life: if chunky {
                14 + (rng.f() * 6.) as u8
            } else {
                22 + (rng.f() * 21.) as u8
            },
        });
    }
    let extra = puffs.len().saturating_sub(600);
    puffs.drain(..extra);
}

const SETTLE: u32 = 82;
impl Mound {
    fn height(&self, x: f32, progress: f32) -> f32 {
        let u = (x - self.x) / (self.half * (0.54 + 0.46 * progress));
        self.high * progress * bell(u) * (1.0 + 0.075 * (9. * u).sin() - 0.04 * (17. * u).sin())
    }
    fn draw(&self, cv: &mut Canvas, s: &Surface, h: &[f32]) {
        let t = (self.age as f32 / SETTLE as f32).min(1.);
        let rise = ease(t * 1.28);
        let base = s.y;
        let left = (self.x - self.half).max(s.l).max(0.) as i32;
        let right = (self.x + self.half).min(s.r).min(cv.w as f32) as i32;
        if left >= right {
            return;
        }
        cv.mark(left as f32, base - MAXH - 2., right as f32, base);
        for x in left..right {
            let height = self.height(x as f32, rise).min(MAXH);
            let top = base - height;
            let end = base - depth(s, h, x as f32);
            for y in top.floor() as i32..end.ceil() as i32 {
                cv.blend(
                    x,
                    y,
                    art::grain(x - self.x as i32, y - base as i32),
                    y as f32 + 1. - top,
                );
            }
        }
        // Crumbs move in window-local coordinates. Their lower edges sink
        // into the forming bank individually, in order of impact.
        for c in &self.pieces {
            let q = ((t - c.delay) / (1. - c.delay)).clamp(0., 1.);
            let x = self.x + c.dx + c.drift * (q * (2. - q));
            if x < s.l || x >= s.r {
                continue;
            }
            let y = base - c.up - c.kick * q + 173. * q * q;
            let surface = base - depth(s, h, x).max(self.height(x, rise));
            if y - c.radius >= surface {
                continue;
            }
            let r = c.radius;
            cv.mark(x - r - 1., y - r - 1., x + r + 1., y + r + 1.);
            for j in (y - r).floor() as i32..(y + r).min(surface).ceil() as i32 {
                let dy = (j as f32 - y) / r;
                let width =
                    r * (1. - dy * dy).max(0.).sqrt() * (1. + 0.11 * (dy * 5. + c.dx).sin());
                let color = if dy > 0.38 { 0xCBD8E2 } else { 0xF1F5F6 };
                for i in (x - width).floor() as i32..=(x + width).ceil() as i32 {
                    cv.blend(i, j, color, width + 0.5 - (i as f32 - x).abs());
                }
            }
        }
    }
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn on_snow(y: f32, base: f32, h: f32) -> bool {
    h > 1.15 && y < base + 10.0 && y >= base - 40.0
}

fn bell(t: f32) -> f32 {
    let edge = (-4.5f32).exp();
    (((-4.5 * t * t).exp() - edge) / (1.0 - edge)).max(0.0)
}

fn spread(prev: f32) -> f32 {
    (prev + 0.618034) % 1.0
}

#[derive(Default)]
struct Rub {
    path: f32,
    leg: f32,
    dir: f32,
    turns: u32,
    long: bool,
}
impl Rub {
    fn reset(&mut self) {
        *self = Rub::default();
    }
    fn add(&mut self, dx: f32) -> bool {
        if dx != 0.0 {
            if self.dir != 0.0 && dx.signum() != self.dir {
                if self.long {
                    self.turns = 0;
                    self.path = 0.0;
                    self.long = false;
                } else {
                    self.turns += 1;
                }
                self.leg = 0.0;
            }
            self.dir = dx.signum();
            self.leg += dx.abs();
            self.path += dx.abs();
            if self.leg > 300.0 {
                self.long = true;
            }
        }
        !self.long && self.turns >= 1 && self.path > 60.0
    }
}

#[allow(clippy::too_many_arguments)] // One physics step over independent scene buffers
fn step_balls(
    balls: &mut Vec<Ball>,
    held: &[(u32, f32, f32)],
    surf: &[Surface],
    heaps: &mut HashMap<usize, Vec<f32>>,
    mounds: &mut Vec<Mound>,
    puffs: &mut Vec<Puff>,
    rng: &mut Rng,
    tree: &mut Tree,
    tree_enabled: bool,
    sw: f32,
    floor: f32,
    mx: f32,
    my: f32,
) {
    balls.sort_by(|a, b| b.y.total_cmp(&a.y));
    // Snapshot complete stacks before recomputing support for this tick.
    let stacked: Vec<u32> = balls
        .iter()
        .filter(|b| b.under != 0 || b.top)
        .map(|b| b.id)
        .collect();
    for b in balls.iter_mut() {
        b.carried = b.carried.saturating_sub(1);
        b.top = false;
        if b.join != 0 {
            b.join = b.join.saturating_add(1);
        }
    }
    let mut before = [0.0f32; 40];
    for (i, b) in balls.iter().enumerate() {
        before[i] = b.x;
    }
    let mut broken: Vec<u32> = Vec::new();
    let mut fallen: Vec<u32> = Vec::new();

    // Sweep guided balls against the whole figure, including a base that sorts
    // after the moving ball. A slow, vertical placement is handled by sockets.
    for ball in balls
        .iter()
        .filter(|b| b.guided.is_some() && b.under == 0 && !b.top && !stacked.contains(&b.id))
    {
        let dx = ball.guided.unwrap();
        if dx.abs() < 0.16 {
            continue;
        }
        for body in balls.iter().filter(|p| {
            stacked.contains(&p.id) && !held.iter().any(|h| h.0 == p.id) && p.carried == 0
        }) {
            let dist = body.x - ball.x;
            let dy = body.y - ball.y;
            let radius = ball.r + body.r;
            if dx * dist <= 0.0 || dy > 0.48 * radius {
                continue;
            }
            let nearest = (dist.abs() - dx.abs()).max(0.0);
            if nearest * nearest + dy * dy <= radius * radius {
                fallen.push(body.id);
                broken.push(ball.id);
                break;
            }
        }
    }
    for a in balls
        .iter()
        .filter(|a| held.len() == 1 && held[0].0 == a.id)
    {
        for o in balls.iter().filter(|o| !held.iter().any(|g| g.0 == o.id)) {
            if stacked.contains(&o.id) {
                let sum = a.r + o.r;
                let dx = o.x - a.x;
                let dy = o.y - a.y;
                if o.carried == 0
                    && dy.abs() < sum * 0.45
                    && dx * a.vx > 0.0
                    && a.vx.abs() > 1.4
                    && a.vy.abs() < a.vx.abs() * 0.38
                    && o.level == 0
                    && dx * dx + dy * dy <= sum * sum
                {
                    fallen.push(o.id);
                    broken.push(a.id);
                }
                continue;
            }
            // Loose balls remain safe until the player releases the drag.
        }
    }
    for n in 0..balls.len() {
        let mut b = balls[n];
        if broken.contains(&b.id) {
            continue;
        }
        gaze(&mut b, mx, my);
        if held.iter().any(|g| g.0 == b.id) {
            if let Some(k) = balls.iter().position(|o| o.id == b.under) {
                balls[k].top = true;
            }
            if held.len() == 1 && tree_enabled && tree.impact(&mut b, true) {
                broken.push(b.id);
            }
            balls[n] = b;
            continue;
        }
        let (was_x, was_y, was_on) = (b.x, b.y, b.on);
        let guided = b.guided.take();
        if b.under != 0 {
            b.vx = 0.0;
        }
        b.vy = (b.vy + 0.94 * DT).min(25.0);
        b.x += guided.unwrap_or(b.vx * DT);
        b.y += b.vy * DT;
        if b.carried == 0 && tree_enabled && tree.impact(&mut b, false) {
            broken.push(b.id);
        }
        if b.x < b.r || b.x > sw - b.r {
            if guided.is_none() && b.vx.abs() > 16.0 {
                broken.push(b.id);
            }
            b.x = b.x.clamp(b.r, (sw - b.r).max(b.r));
            b.vx *= -0.27;
        }
        let (mut target, mut level, mut on) = (floor - b.r, 0, 0usize);
        let mut support: Option<usize> = None;
        let mut slope = 0.0f32;
        let mut powder = 0.0f32;
        for (i, s) in surf.iter().enumerate() {
            if b.x < s.l || b.x >= s.r || !visible(surf, i, b.x) {
                continue;
            }
            let Some(heap) = heaps.get(&s.key) else {
                continue;
            };
            let profile = |x: f32| {
                let mut height = depth(s, heap, x);
                for m in mounds
                    .iter()
                    .filter(|m| m.on == s.key && m.age >= SETTLE && (x - m.x).abs() < m.half)
                {
                    height = height.max(m.high * bell((x - m.x) / m.half));
                }
                height
            };
            let height = profile(b.x);
            let t = s.y - height - b.r;
            if t <= target && (s.key == 0 || was_on == s.key || was_y + b.r <= t + b.r + 0.5) {
                target = t;
                on = s.key;
                let d = (b.r * 0.65).max(STEP);
                slope = (profile(b.x - d) - profile(b.x + d)) / (2.0 * d);
                powder = depth(s, heap, b.x);
            }
        }
        for (k, other) in balls.iter_mut().take(n).enumerate() {
            let o = *other;
            if broken.contains(&o.id) {
                continue;
            }
            if held.iter().any(|g| g.0 == o.id) {
                continue;
            }
            let (ox, oy, sum) = (b.x - o.x, b.y - o.y, b.r + o.r);
            let allied = b.under == o.id || o.under == b.id;
            let separate = stacked.contains(&b.id) != stacked.contains(&o.id) && !allied;
            if separate && (b.carried > 0 || o.carried > 0) {
                continue;
            }
            if separate && ox * ox + oy * oy <= sum * sum {
                let (target_ball, incoming) = if stacked.contains(&o.id) {
                    (o, b)
                } else {
                    (b, o)
                };
                let approach = (incoming.x - target_ball.x) * (incoming.vx - target_ball.vx);
                if incoming.y > target_ball.y - sum * 0.49
                    && approach < -0.08 * sum
                    && (incoming.vx - target_ball.vx).abs() > 0.65
                {
                    fallen.push(target_ball.id);
                    broken.push(incoming.id);
                    continue;
                }
            }
            if impact_breaks(&b, &o) && !crush(&b, &o) && !allied {
                if separate {
                    let (victim, other) = if stacked.contains(&o.id) {
                        (o.id, b.id)
                    } else {
                        (b.id, o.id)
                    };
                    fallen.push(victim);
                    broken.push(other);
                    continue;
                }
                broken.push(b.id);
                broken.push(o.id);
            }
            if (b.under == o.id && ox.abs() < sum * 0.8
                || (ox.abs() < sum * 0.56 && was_y <= o.y - o.r * 0.4 && was_y < o.y - sum * 0.48))
                && !o.top
                && (o.on != AIR || b.under == o.id)
            {
                let t = o.y - sum * 0.82;
                if t < target {
                    target = t;
                    level = o.level + 1;
                    on = o.on;
                    support = Some(k);
                }
            } else {
                let d = (ox * ox + oy * oy).sqrt().max(0.1);
                if d < sum * 0.95 && o.level == 0 && b.level == 0 {
                    let push = (sum * 0.95 - d) * ox.signum();
                    let share = o.r * o.r / (o.r * o.r + b.r * b.r);
                    b.x += push * share;
                    other.x -= push * (1.0 - share);
                    if (b.vx - o.vx) * ox < 0.0 {
                        let impulse = (b.vx - o.vx) * 1.16;
                        b.vx -= impulse * share;
                        other.vx += impulse * (1.0 - share);
                    }
                }
            }
        }
        let old_under = b.under;
        b.under = 0;
        if b.y >= target && support.is_none() && b.vy > FALL_BREAK + 0.23 * powder {
            broken.push(b.id);
        }
        if support.is_some_and(|k| balls[k].id == old_under)
            || b.y >= target
            || (support.is_none()
                && was_on == on
                && b.vy >= 0.0
                && (guided.is_some() || b.y >= target - 1.6))
            || (support.is_some() && b.y >= target - 0.6 && b.vy >= 0.0)
        {
            if b.vy > 4. && support.is_none() && !broken.contains(&b.id) {
                landing(puffs, rng, b.x, target + b.r, b.r, b.vy);
            }
            if let Some(k) = support {
                if level != b.level && b.style < 6 {
                    b.style = if level == 2 { 1 } else { 0 };
                }
                if b.join == 27 && old_under == balls[k].id {
                    for side in [-1.0f32, 1.] {
                        powder_spray(
                            puffs,
                            rng,
                            b.x + side * b.r * 0.70,
                            target + b.r * 0.76,
                            side * 4.0,
                            21.,
                        );
                    }
                }
                balls[k].top = true;
                let heavy =
                    crush(&b, &balls[k]) || (level >= 2 && b.r >= 14.0 && b.r > balls[k].r * 1.12);
                b.under = balls[k].id;
                if old_under != balls[k].id {
                    b.join = 1;
                    b.lift = -0.18 * (b.r + balls[k].r);
                    b.slide = 0.0;
                }
                if collapses(level, b.r, balls[k].r) || heavy {
                    fallen.push(b.id);
                }
                let carried = balls[k].x - before[k];
                b.x += carried + (balls[k].x - b.x) * 0.065;
                b.vx = 0.0;
                b.vy = balls[k].vy;
            } else {
                let distance = (b.x - was_x).abs();
                if was_on == on && b.level == 0 && distance > 0.0 {
                    if let (Some(s), Some(h)) =
                        (surf.iter().find(|s| s.key == on), heaps.get_mut(&on))
                    {
                        let previous = b.r;
                        let old_depth = depth(s, h, b.x);
                        gather_path(&mut b, s, h, was_x);
                        let new_depth = depth(s, h, b.x);
                        if previous < b.r {
                            powder_spray(
                                puffs,
                                rng,
                                b.x + b.vx.signum() * b.r * 0.75,
                                s.y - old_depth,
                                b.vx,
                                distance,
                            );
                        }
                        target += old_depth - new_depth + previous - b.r;
                        if guided.is_none() {
                            b.vx *= (previous / b.r).powi(2);
                        }
                    }
                }
                b.angle = (b.angle + (b.x - was_x) / b.r).rem_euclid(std::f32::consts::TAU);
                b.vx = brake(b.vx, slope, powder, b.r);
                b.vy = if b.vy > 6.0 {
                    -b.vy * 0.14 / (1.0 + 0.22 * powder)
                } else {
                    0.0
                };
            }
            b.y = target;
            b.level = level;
            b.on = on;
        } else {
            b.on = AIR;
            b.level = 0;
        }
        balls[n] = b;
    }
    if tree_enabled {
        tree.shed(puffs, rng);
    }
    let links: Vec<_> = if fallen.is_empty() {
        Vec::new()
    } else {
        balls.iter().map(|b| (b.id, b.under)).collect()
    };
    for id in fallen {
        if broken.contains(&id) || !balls.iter().any(|b| b.id == id) {
            continue;
        }
        let ids = group(&links, id);
        let parts: Vec<Ball> = balls
            .iter()
            .filter(|b| ids.contains(&b.id))
            .copied()
            .collect();
        let Some(root) = parts.iter().max_by(|a, b| a.y.total_cmp(&b.y)).copied() else {
            continue;
        };
        let size: f32 = parts.iter().map(|b| b.r).sum();
        let base = surf
            .iter()
            .find(|s| s.key == root.on)
            .map_or(floor, |s| s.y);
        let half = (size * 1.60).clamp(42., 112.);
        let push = balls
            .iter()
            .filter(|p| broken.contains(&p.id) && (p.x - root.x).abs() < half)
            .map(|p| p.vx)
            .sum::<f32>()
            .clamp(-9., 9.);
        let mut pieces = Vec::with_capacity(parts.len() * 18);
        for part in &parts {
            let p = transform(part);
            for i in 0..18 {
                let a = i as f32 * 2.39996;
                let radial = p.r * 0.88 * ((i as f32 + 0.5) / 18.).sqrt();
                let dx = radial * a.cos();
                pieces.push(Chunk {
                    dx: p.x - root.x + dx,
                    up: base - p.y + radial * a.sin(),
                    radius: p.r * (0.22 + rng.f() * 0.16),
                    drift: dx * 1.55 + push * 1.45 + (rng.f() - 0.5) * half * 0.60,
                    kick: rng.f() * 27. - 5.,
                    delay: 0.034 * p.level as f32 + 0.05 * rng.f(),
                });
            }
            burst(puffs, rng, p.x, p.y, p.r * 0.34, push);
        }
        for part in &parts {
            broken.retain(|id| *id != part.id);
        }
        mounds.push(Mound {
            x: root.x,
            on: root.on,
            pieces,
            half,
            high: ((size * 0.68).clamp(18., 26.) + (base - root.y - root.r).max(0.)).min(MAXH),
            age: 0,
            #[cfg(test)]
            part_count: parts.len(),
        });
        balls.retain(|b| !ids.contains(&b.id));
    }
    for b in balls.iter().filter(|b| broken.contains(&b.id)) {
        burst(puffs, rng, b.x, b.y, b.r, b.vx);
        if let (Some(s), Some(heap)) = (surf.iter().find(|s| s.key == b.on), heaps.get_mut(&b.on)) {
            if b.x >= s.l && b.x < s.r {
                deposit(heap, ((b.x - s.l) / STEP) as usize, b.r * 0.6);
            }
        }
    }
    balls.retain(|b| !broken.contains(&b.id));
    if !broken.is_empty() {
        for b in balls.iter_mut() {
            if broken.contains(&b.under) {
                b.under = 0;
                b.level = 0;
                b.on = AIR;
            }
        }
    }
}
fn in_rect(r: &Rect, x: f32, y: f32) -> bool {
    x >= r.l as f32 && x < r.r as f32 && y >= r.t as f32 && y < r.b as f32
}
fn mask_tree(cv: &mut Canvas, t: &Tree) {
    let w = (72.0 * t.size() + 23.0) as i32;
    for r in &t.covers {
        let a = r.l.max(t.x as i32 - w).max(0);
        let b = r.r.min(t.x as i32 + w).min(cv.w);
        if a >= b {
            continue;
        }
        for y in r.t.max(0).max((t.y - TREE_H * t.size() - 28.0) as i32)
            ..r.b.min(cv.h).min(t.y as i32 + 6)
        {
            cv.px[(y * cv.w + a) as usize..(y * cv.w + b) as usize].fill(0);
        }
    }
}
// A click can arrive between two cursor samples. Only the circles are
// clickable on this separate, non-activating layer. Other pixels stay free.
struct Targets {
    hwnd: H,
    shown: bool,
    last: Vec<(i32, i32, i32)>,
    next: Vec<(i32, i32, i32)>,
}
impl Targets {
    unsafe fn new(w: i32, h: i32) -> Self {
        let hwnd = CreateWindowExW(
            0x08080088,
            wide("STATIC").as_ptr(),
            wide("SnowRust targets").as_ptr(),
            0x80000104,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if !hwnd.is_null() {
            SetLayeredWindowAttributes(hwnd, 0, 1, 2);
        }
        Self {
            hwnd,
            shown: false,
            last: Vec::new(),
            next: Vec::new(),
        }
    }
    unsafe fn hide(&mut self) {
        if self.shown {
            ShowWindow(self.hwnd, 0);
            self.shown = false;
        }
    }
    unsafe fn update(&mut self, balls: &[Ball], masks: &[Rect]) {
        if self.hwnd.is_null() || balls.is_empty() {
            self.hide();
            return;
        }
        self.next.clear();
        self.next.extend(balls.iter().map(|b| {
            let p = transform(b);
            (
                p.x.round() as i32,
                p.y.round() as i32,
                (p.r + 3.0).round() as i32,
            )
        }));
        for r in masks {
            self.next.push((r.l, r.t, -1));
            self.next.push((r.r, r.b, -1));
        }
        if self.shown && self.last == self.next {
            return;
        }
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_null() {
            self.hide();
            return;
        }
        for &(x, y, r) in &self.next[..balls.len()] {
            let e = CreateEllipticRgn(x - r, y - r, x + r + 1, y + r + 1);
            if !e.is_null() {
                CombineRgn(region, region, e, 2);
                DeleteObject(e);
            }
        }
        for r in masks {
            let cut = CreateRectRgn(r.l, r.t, r.r, r.b);
            if !cut.is_null() {
                CombineRgn(region, region, cut, 4);
                DeleteObject(cut);
            }
        }
        if SetWindowRgn(self.hwnd, region, 1) == 0 {
            DeleteObject(region);
            self.hide();
            return;
        }
        std::mem::swap(&mut self.last, &mut self.next);
        if !self.shown {
            ShowWindow(self.hwnd, 8);
            self.shown = true;
        }
    }
}
// EnumWindows returns front-to-back order. Subtract only windows above the
// panel, so partially visible controls remain free of snow and hit targets.
fn panel_regions(panel: Rect, above: &[Rect], out: &mut Vec<Rect>) {
    out.clear();
    if panel.l >= panel.r || panel.t >= panel.b {
        return;
    }
    out.push(panel);
    for cover in above {
        for i in (0..out.len()).rev() {
            let p = out[i];
            let (l, r, t, b) = (
                p.l.max(cover.l),
                p.r.min(cover.r),
                p.t.max(cover.t),
                p.b.min(cover.b),
            );
            if l >= r || t >= b {
                continue;
            }
            out.swap_remove(i);
            if p.t < t {
                out.push(Rect { b: t, ..p });
            }
            if p.b > b {
                out.push(Rect { t: b, ..p });
            }
            if p.l < l {
                out.push(Rect { r: l, t, b, ..p });
            }
            if p.r > r {
                out.push(Rect { l: r, t, b, ..p });
            }
        }
    }
}

fn resize_ground(ground: &mut Vec<f32>, width: f32) {
    let n = (width / STEP) as usize + 1;
    if ground.len() < 2 || n < 2 {
        ground.resize(n, 0.);
    } else if n != ground.len() {
        let ratio = (ground.len() - 1) as f32 / (n - 1) as f32;
        *ground = (0..n)
            .map(|i| {
                let p = i as f32 * ratio;
                let j = (p as usize).min(ground.len() - 2);
                ground[j] + (ground[j + 1] - ground[j]) * (p - j as f32).clamp(0., 1.)
            })
            .collect();
    }
}

fn freeze(paused: bool, fullscreen: bool) -> (bool, bool) {
    (paused || fullscreen, fullscreen)
}
fn main() {
    unsafe {
        let name = wide("ClaudeSnowRust"); // Preserve the single-instance lock used in v6.
        let _mutex = CreateMutexW(null_mut(), 1, name.as_ptr());
        if GetLastError() == 183 {
            let t = wide("Snow Rust");
            let old = ui::FindWindowW(wide("Static").as_ptr(), t.as_ptr());
            if !old.is_null() {
                ShowWindow(old, 9);
                ui::SetForegroundWindow(old);
            }
            return;
        }
        SetProcessDPIAware();
        timeBeginPeriod(1);
        SetPriorityClass(GetCurrentProcess(), 0x4000);
        let (mut w, mut h) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let mut work = Rect::default();
        SystemParametersInfoW(0x30, 0, &mut work as *mut _ as *mut c_void, 0);
        let floor = work.b as f32;

        let class = wide("STATIC");
        let win = CreateWindowExW(
            0x80000 | 0x20 | 0x80 | 0x8 | 0x08000000,
            class.as_ptr(),
            null(),
            0x80000100,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if win.is_null() {
            return;
        }
        let (mut dc, mut cv) = ui::surface(w, h);
        ShowWindow(win, 8);

        let (mut sw, mut sh) = (w as f32, h as f32);
        let mut rng = Rng(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos() | 1));
        let mut targets = Targets::new(w, h);
        let mut fir = art::Fir::new();
        let mut weather = Weather::default();
        let mut clock = Clock::default();
        let mut tree = Tree {
            x: 0.92 * sw,
            y: floor,
            ..Tree::default()
        };
        let mut heaps: HashMap<usize, Vec<f32>> = HashMap::new();
        let mut surf = scan(win, sw, floor);
        let mut balls: Vec<Ball> = Vec::new();
        let mut puffs: Vec<Puff> = Vec::new();
        let mut mounds: Vec<Mound> = Vec::new();
        let (mut cur_x, mut cur_y, mut throw_x, mut throw_y) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let (mut next_id, mut tick) = (0u32, 0u32);
        let mut held: Vec<(u32, f32, f32)> = Vec::new();
        let mut solid = false;
        let mut rub = Rub::default();
        let mut sweep = Sweep::default();
        let mut off = 0u32;
        let mut was_tree = false;
        let mut gesture = Gesture::default();
        let mut slips = Vec::<Slip>::new();
        let mut covers = Vec::<Rect>::new();
        let mut last = Instant::now();
        let mut pointer_ready = false;
        let mut frame = 0u32;
        let mut active_until = Instant::now();
        let mut rolling = None::<u32>;
        let (mut was_l, mut was_r, mut hidden) = (false, false, false);
        let mut floor = floor;
        let mut video_windows = Vec::new();
        let mut next_video_check = Instant::now();
        let mut last_fullscreen: Option<Instant> = None;
        let mut last_fg: H = null_mut();
        let mut next_scan = Instant::now();
        let mut follow_until = Instant::now();
        let mut scan_settings = (true, true);
        // MOD_NOREPEAT | MOD_CONTROL | MOD_ALT. Keep polling as a fallback for conflicts.
        let pause_registered = RegisterHotKey(win, 1, 0x4003, 0x53) != 0;
        let quit_registered = RegisterHotKey(win, 2, 0x4003, 0x51) != 0;
        let mut was_key = false;
        let mut menus: Vec<Rect> = Vec::new();
        let mut above_panel = Vec::new();
        let mut masks = Vec::new();
        let mut last_panel = Rect::default();
        let mut last_amount = 0.4;
        let mut press_at = None;
        let mut release_at = None;
        let mut msg: Msg = std::mem::zeroed();
        let mut panel = ui::Panel::new(w, h);
        let mut set = ui::Settings {
            amount: 0.4,
            wind: 0.25,
            on_windows: true,
            paused: false,
            clear: false,
            quit: false,
            tree: true,

            scale: 1.35,
            behind: true,
        };

        loop {
            let start = Instant::now();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                if msg.h == win && msg.m == 0x0312 {
                    match msg.w {
                        1 if pause_registered => set.paused = !set.paused,
                        2 if quit_registered => return,
                        _ => {}
                    }
                    continue;
                }
                if msg.h == panel.win && matches!(msg.m, 0x201..=0x203) {
                    panel.button(&mut set, &msg.pt, msg.m != 0x202);
                }
                if msg.h == win || msg.h == targets.hwnd {
                    let point = (msg.pt.x as f32, msg.pt.y as f32);
                    match msg.m {
                        0x201 => {
                            press_at = Some(point);
                            release_at = None;
                        }
                        0x202 => release_at = Some(point),
                        _ => {}
                    }
                }
                DispatchMessageW(&msg);
            }
            let down = |k: i32| GetAsyncKeyState(k) < 0;
            if !quit_registered && down(0x11) && down(0x12) && down(0x51) {
                return;
            }
            if !panel.update(&mut set) || set.quit {
                return;
            }
            if set.clear && !set.paused {
                set.clear = false;
                gesture = Gesture::default();
                balls.clear();
                held.clear();
                rolling = None;
                sweep = Sweep::default();
                rub.reset();
                puffs.clear();
                mounds.clear();
            }
            frame = frame.wrapping_add(1);
            let elapsed = if pointer_ready {
                start.duration_since(last).as_secs_f64()
            } else {
                0.0
            };
            last = start;
            let fg = GetForegroundWindow();
            let display = (GetSystemMetrics(0), GetSystemMetrics(1));
            if start >= next_video_check {
                next_video_check = start + Duration::from_millis(100);
                if fullscreen_on_primary(
                    display.0,
                    display.1,
                    [win, targets.hwnd, panel.win],
                    &mut video_windows,
                ) {
                    last_fullscreen = Some(start);
                }
            }

            let key = !pause_registered && down(0x11) && down(0x12) && down(0x53);
            if key && !was_key {
                set.paused = !set.paused;
            }
            was_key = key;
            let (frozen, hide) = freeze(
                set.paused,
                last_fullscreen
                    .is_some_and(|t| start.duration_since(t) < Duration::from_millis(260)),
            );
            if hide != hidden {
                hidden = hide;
                if hide {
                    timeEndPeriod(1);
                } else {
                    timeBeginPeriod(1);
                    next_scan = start;
                }
                ShowWindow(win, if hide { 0 } else { 8 });
            }

            let resized = display != (w, h) && display.0 > 0 && display.1 > 0 && !hidden;
            if resized {
                let ratio = display.0 as f32 / sw;
                (w, h) = display;
                (sw, sh) = (w as f32, h as f32);
                ui::replace_surface(&mut dc, &mut cv, w, h);
                panel.resize(w, h);
                panel.update(&mut set);
                targets.hide();
                SetWindowPos(targets.hwnd, 0, 0, 0, w, h, 0x16);
                resize_ground(heaps.entry(0).or_default(), sw);
                tree.x *= ratio;
                for b in &mut balls {
                    if b.on == 0 || b.on == AIR {
                        b.x *= ratio;
                    }
                }
                for mound in &mut mounds {
                    if mound.on == 0 {
                        mound.x *= ratio;
                    }
                }
                for f in &mut weather.flakes {
                    f.x *= ratio;
                }
                next_scan = start;
            }
            let mut pr = Rect::default();
            if IsIconic(panel.win) == 0 {
                GetWindowRect(panel.win, &mut pr);
            }
            let panel_changed = pr != last_panel;
            if frozen {
                targets.hide();
                // Keep the last layered frame intact during a manual pause.
                if solid {
                    SetWindowLongW(win, -20, 0x080800A8);
                    solid = false;
                }
                if pointer_ready {
                    for b in balls
                        .iter_mut()
                        .filter(|b| held.iter().any(|g| g.0 == b.id))
                    {
                        b.vx = 0.0;
                        b.vy = 0.0;
                    }
                }
                pointer_ready = false;
                press_at = None;
                release_at = None;
                held.clear();
                rolling = None;
                sweep = Sweep::default();
                rub.reset();
                tree.grab = None;
                // Recompose only when the window mask changes. Physics stays frozen.
                if hidden || (!panel_changed && !resized && fg == last_fg) {
                    panel.wait(
                        &mut set,
                        start,
                        if hidden {
                            180
                        } else if fg == panel.win {
                            30
                        } else {
                            55
                        },
                    );
                    continue;
                }
            }
            if frame % 6 == 0 || resized {
                menus = popups(win, w, h);
            }
            if frame % 15 == 0 || resized {
                if menus.is_empty() {
                    SetWindowPos(win, -1, 0, 0, 0, 0, 0x13);
                }
                let mut wa = Rect::default();
                if SystemParametersInfoW(0x30, 0, &mut wa as *mut _ as *mut c_void, 0) != 0 {
                    if resized {
                        tree.y += wa.b as f32 - floor;
                    }
                    floor = wa.b as f32;
                }
            }

            let mut moving = false;
            // Re-enumerate for window drags, focus changes and desktop changes.
            // A snowball drag only needs current cursor coordinates.
            let refresh = panel_changed
                || start >= next_scan
                || fg != last_fg
                || surf.iter().any(|s| s.key != 0 && IsIconic(s.key as H) != 0)
                || start < follow_until
                || (!panel.dragging()
                    && down(1)
                    && held.is_empty()
                    && rolling.is_none()
                    && tree.grab.is_none())
                || scan_settings != (set.on_windows, set.behind);
            if refresh {
                last_fg = fg;
                if !frozen {
                    scan_settings = (set.on_windows, set.behind);
                }
                let (on_windows, behind) = scan_settings;
                next_scan = start + Duration::from_millis(125);
                let mut new = scan(win, sw, floor);
                covers.clear();
                above_panel.clear();
                let mut above = fg != panel.win && pr != Rect::default();
                for s in &new {
                    if s.key == panel.win as usize {
                        above = false;
                        continue;
                    }
                    if s.key == 0 {
                        continue;
                    }
                    let r = Rect {
                        l: s.l as i32,
                        r: s.r as i32,
                        t: s.y as i32,
                        b: s.bottom as i32,
                    };
                    if above && r.l < pr.r && r.r > pr.l && r.t < pr.b && r.b > pr.t {
                        above_panel.push(r);
                    }
                    if behind {
                        covers.push(r);
                    }
                }
                if !on_windows {
                    new.retain(|s| s.key == 0);
                }
                for z in &new {
                    if let Some(a) = surf.iter().find(|a| a.key == z.key) {
                        if shifted(a, z) {
                            if z.key != 0 {
                                moving = true;
                                follow_until = start + Duration::from_millis(140);
                            }
                            follow_window(a, z, &mut balls, &mut mounds);
                        }
                    }
                }
                for (i, old) in surf.iter().enumerate() {
                    if old.key == 0 || new.iter().any(|s| s.key == old.key) {
                        continue;
                    }
                    remove_sill(&surf, i, &mut heaps, &mut slips, &mut rng, sw, on_windows);
                    mounds.retain(|m| m.on != old.key);
                }
                surf = new;

                heaps.retain(|k, _| *k == 0 || IsWindow(*k as H) != 0);
                for s in &surf {
                    let heap = heaps.entry(s.key).or_default();
                    heap.resize(len_of(s), 0.0);
                }
            }
            panel_regions(pr, &above_panel, &mut masks);
            if !frozen {
                if set.tree != was_tree {
                    tree = Tree {
                        x: tree.x,
                        y: -4.,
                        vy: 2.,
                        bend: -4.,
                        ..Tree::default()
                    };
                }
                was_tree = set.tree;
                tree.scale = set.scale;
                last_amount = set.amount;
            }
            tree.covers.clone_from(&covers);
            tree.covers.extend_from_slice(&masks);
            masks.extend_from_slice(&menus);
            let mut m = Pt { x: 0, y: 0 };
            GetCursorPos(&mut m);
            let mouse = (m.x as f32, m.y as f32);
            let (l, r) = (down(1), down(2));
            if (l && (solid || !held.is_empty()))
                || r
                || (mouse != (cur_x, cur_y)
                    && (surf
                        .iter()
                        .any(|s| (s.y - mouse.1).abs() < 42. && mouse.0 >= s.l && mouse.0 < s.r)
                        || balls.iter().any(|b| {
                            (b.x - mouse.0).abs() < b.r + 55. && (b.y - mouse.1).abs() < b.r + 55.
                        })))
            {
                active_until = start + Duration::from_millis(200);
            }
            if !pointer_ready && !frozen {
                (cur_x, cur_y) = mouse;
                pointer_ready = true;
                was_l = l;
                was_r = r;
            }
            let steps = if frozen { 0 } else { clock.steps(elapsed) };
            if steps == 0 && !frozen {
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            let first_press = press_at.take().filter(|_| !was_l);
            let mouse = if !l && (was_l || first_press.is_some()) {
                release_at.take().unwrap_or(mouse)
            } else {
                release_at = None;
                mouse
            };
            if first_press.is_some() && steps == 1 && !l {
                release_at = Some(mouse);
            }
            if (l && !was_l) || (r && !was_r) || first_press.is_some() {
                (cur_x, cur_y) = first_press.unwrap_or(mouse);
            }
            for step in 0..steps {
                tick = tick.wrapping_add(1);
                let first = step == 0 && first_press.is_some();
                let l = l || first || (was_l && step + 1 < steps);
                let remaining = (steps - step) as f32;
                let (dx, dy) = if first {
                    (0., 0.)
                } else {
                    ((mouse.0 - cur_x) / remaining, (mouse.1 - cur_y) / remaining)
                };
                cur_x += dx;
                cur_y += dy;
                let (mx, my) = (cur_x, cur_y);
                weather.advance(set.amount, set.wind, sw, sh, &mut rng);
                weather.settle(
                    &surf,
                    &mut heaps,
                    &mut rng,
                    floor,
                    set.tree.then_some(&mut tree),
                );
                if tick % 6 == 0 {
                    for (i, s) in surf.iter().enumerate() {
                        if let Some(heap) = heaps.get_mut(&s.key) {
                            let sides =
                                [visible(&surf, i, s.l + 0.5), visible(&surf, i, s.r - 0.5)];
                            settle_bank(s, heap, tick, sides, &mut puffs, &mut rng);
                        }
                    }
                }
                slips.retain_mut(|p| p.step(floor));
                for p in puffs.iter_mut() {
                    let before_y = p.y;
                    p.vy += 0.38 * DT;
                    p.vx *= 0.99247;
                    p.x += p.vx * DT;
                    p.y += p.vy.min(13.0) * DT;
                    if p.vy > 0.0 {
                        for (i, s) in surf.iter().enumerate() {
                            if p.y < s.y - MAXH
                                || before_y > s.y
                                || p.x < s.l
                                || p.x >= s.r
                                || !visible(&surf, i, p.x)
                            {
                                continue;
                            }
                            let Some(h) = heaps.get_mut(&s.key) else {
                                continue;
                            };
                            let level = s.y - depth(s, h, p.x);
                            if before_y <= level && level <= p.y {
                                let col = ((p.x - s.l) / STEP) as usize;
                                deposit(h, col, 0.16);
                                p.life = 0;
                                break;
                            }
                        }
                    }
                    if tick % 3 == 0 {
                        p.life = p.life.saturating_sub(1);
                    }
                }
                puffs.retain(|p| p.life > 0 && p.y < floor);

                let press = l && !was_l;
                let blocked = masks.iter().any(|q| in_rect(q, mx, my));
                let over = if blocked {
                    None
                } else {
                    balls.iter().rposition(|raw| {
                        let b = transform(raw);
                        (b.x - mx).powi(2) + (b.y - my).powi(2) <= (b.r + 3.5).powi(2)
                    })
                };
                let over_tree = set.tree && !blocked && over.is_none() && tree.hit(mx, my);
                let snow = if blocked || over_tree {
                    None
                } else {
                    surf.iter().enumerate().find_map(|(i, s)| {
                        if mx < s.l
                            || mx >= s.r
                            || my < s.y - 40.0
                            || my > s.y + 8.0
                            || !visible(&surf, i, mx)
                        {
                            return None;
                        }
                        let h = depth(s, heaps.get(&s.key)?, mx);
                        on_snow(my, s.y, h).then_some((i, h))
                    })
                };
                let contact =
                    snow.filter(|&(i, h)| my >= surf[i].y - h - 4.0 && my <= surf[i].y + 1.0);
                if r && !was_r && !l && !blocked {
                    if let Some(i) = over {
                        if balls[i].level > 0 && !balls[i].top {
                            balls[i].style = match balls[i].style {
                                0 | 1 => 6,
                                10 => 0,
                                s => s + 1,
                            };
                        } else {
                            let b = balls.remove(i);
                            burst(&mut puffs, &mut rng, b.x, b.y, b.r, b.vx);
                        }
                    } else {
                        mounds.retain(|m| {
                            let base = surf.iter().find(|s| s.key == m.on).map_or(floor, |s| s.y);
                            !((mx - m.x).abs() < m.half * 0.5 && my < base && my > base - m.high)
                        });
                    }
                }
                if press && !r {
                    throw_x = 0.0;
                    throw_y = 0.0;
                    sweep = Sweep::default();
                    if let Some(i) = over.filter(|_| solid || targets.shown || first) {
                        rolling = None;
                        let links: Vec<_> = balls.iter().map(|b| (b.id, b.under)).collect();
                        let ids = if down(0x10) || (balls[i].level > 0 && !balls[i].top) {
                            detach(&mut balls[i]);
                            vec![balls[i].id]
                        } else {
                            group(&links, balls[i].id)
                        };
                        held = balls
                            .iter()
                            .filter(|b| ids.contains(&b.id))
                            .map(|b| (b.id, b.x - mx, b.y - my))
                            .collect();
                    } else if solid && over_tree {
                        tree.grab = Some((tree.x - mx, tree.y - my));
                    } else if solid && contact.is_some() {
                        sweep.pressed = true;
                    }
                }
                // Use the final sampled point before resolving a drop. In particular,
                // a short fast move and button-up can arrive in the same frame.
                if !l {
                    if was_l {
                        for &(id, ox, oy) in &held {
                            if let Some(b) = balls.iter_mut().find(|b| b.id == id) {
                                move_held(b, (mx, my), (ox, oy), (throw_x, throw_y), sw, floor);
                            }
                        }
                        if let Some(h) = heaps.get(&0) {
                            floor_contact(&mut balls, &held, floor, h);
                        }
                        release(&mut balls, &held);
                        rolling = None;
                        rub.reset();
                        sweep = Sweep::default();
                    }
                    held.clear();
                    tree.grab = None;
                }
                was_l = l;
                was_r = r;
                gesture.track(
                    snow.is_some()
                        || surf
                            .iter()
                            .any(|s| mx >= s.l && mx < s.r && (s.y - my).abs() < 32.0),
                    l || rolling.is_some(),
                );
                if !l
                    && !r
                    && held.is_empty()
                    && rolling.is_none()
                    && over.is_none()
                    && dy.abs() < 7.0
                {
                    if let Some((i, _)) = contact {
                        let s = &surf[i];
                        if let Some(h) = heaps.get_mut(&s.key) {
                            brush(s, h, mx, dx, &mut puffs, &mut rng);
                        }
                    }
                }
                let sweeping = (!l || sweep.pressed)
                    && !r
                    && !blocked
                    && !over_tree
                    && held.is_empty()
                    && (rolling.is_some() || dx.abs() <= 80.0)
                    && dy.abs() <= 26.0;
                if !sweeping {
                    rolling = None;
                    rub.reset();
                    sweep.update(None, 0.0, 0.0);
                } else if rolling.is_none() {
                    if dx.abs() > 0.1 && dy.abs() < 5.0 && !l {
                        rolling = balls
                            .iter()
                            .find(|b| {
                                b.on != AIR
                                    && b.level == 0
                                    && !b.top
                                    && b.x >= mx.min(mx - dx) - b.r - 1.5
                                    && b.x <= mx.max(mx - dx) + b.r + 1.5
                                    && (my - b.y).abs() <= b.r + 3.0
                            })
                            .map(|b| b.id);
                    }
                    let swept = sweep.update(contact.map(|(i, _)| surf[i].key), dx, dy);
                    if let Some((i, _)) = snow {
                        off = 0;
                        let s = &surf[i];
                        let rubbed = contact.is_some() && rub.add(dx);
                        if gesture.ready()
                            && rolling.is_none()
                            && (swept || rubbed)
                            && balls.len() < 40
                        {
                            if let Some(h) = heaps.get_mut(&s.key) {
                                if let Some(mut b) = seed(s, h, mx, next_id + 1) {
                                    b.vx = (dx / DT * 0.54).clamp(-7.0, 7.0);
                                    powder_spray(&mut puffs, &mut rng, b.x, b.y, b.vx, 17.0);
                                    next_id += 1;
                                    gesture.commit();
                                    rolling = Some(next_id);
                                    balls.push(b);
                                }
                            }
                            rub.reset();
                        }
                    } else {
                        off = off.saturating_add(1);
                        if off > 30 {
                            rub.reset();
                        }
                    }
                }
                if let Some(b) = balls.iter_mut().find(|b| Some(b.id) == rolling) {
                    gesture.commit();
                    if sweep.pressed && my < b.y - b.r - 3. && (mx - b.x).abs() < b.r + 36. {
                        held.push((b.id, 0., 0.));
                        throw_x = 0.;
                        throw_y = 0.;
                        sweep.pressed = false;
                        rolling = None;
                    } else if !sweep.steer(b, mx, my, dx, sw) {
                        rolling = None;
                    }
                } else {
                    rolling = None;
                }
                if !held.is_empty() {
                    throw_x += (dx / DT - throw_x) * 0.18;
                    throw_y += (dy / DT - throw_y) * 0.18;
                    for &(id, ox, oy) in &held {
                        if let Some(b) = balls.iter_mut().find(|b| b.id == id) {
                            let old = b.x;
                            move_held(b, (mx, my), (ox, oy), (throw_x, throw_y), sw, floor);
                            if held.len() == 1 && (b.x - old).abs() > 0.1 {
                                if let Some((i, _)) = snow {
                                    let s = &surf[i];
                                    if let Some(h) = heaps.get_mut(&s.key) {
                                        let top = s.y - depth(s, h, b.x);
                                        if b.y + b.r >= top - 1.0 && b.y < s.y + 1.0 {
                                            let dist = (b.x - old).abs();
                                            b.angle += (b.x - old) / b.r;
                                            gather_path(b, s, h, old);
                                            b.y = s.y - depth(s, h, b.x) - b.r;
                                            powder_spray(
                                                &mut puffs, &mut rng, b.x, top, b.vx, dist,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(h) = heaps.get(&0) {
                    floor_contact(&mut balls, &held, floor, h);
                }
                if set.tree {
                    let previous = (tree.x, tree.y);
                    tree.step(mx, my, floor, sw, weather.wind);
                    if tree.y >= floor && previous != (tree.x, tree.y) {
                        if let Some(h) = heaps.get_mut(&0) {
                            pack_base(&tree, floor, h, &mut puffs, &mut rng);
                        }
                    }
                }
                let want = if l || r {
                    solid
                } else {
                    over.is_some()
                        || over_tree
                        || (!blocked
                            && balls.iter().any(|b| {
                                (b.x - mx).abs() < b.r + 14.0 && (b.y - my).abs() < b.r + 14.0
                            }))
                        || contact.is_some()
                };
                if want != solid {
                    solid = want;
                    let ex: u32 = 0x80000 | 0x80 | 0x8 | 0x08000000 | if solid { 0 } else { 0x20 };
                    SetWindowLongW(win, -20, ex as i32);
                }

                step_balls(
                    &mut balls,
                    &held,
                    &surf,
                    &mut heaps,
                    &mut mounds,
                    &mut puffs,
                    &mut rng,
                    &mut tree,
                    set.tree,
                    sw,
                    floor,
                    mx,
                    my,
                );
                held.retain(|g| balls.iter().any(|b| b.id == g.0));
                if mounds.len() > 6 {
                    mounds.remove(0);
                }
                for m in mounds.iter_mut() {
                    m.age = m.age.saturating_add(1);
                }
                mounds.retain(|m| {
                    if m.age < SETTLE {
                        return true;
                    }
                    if let Some(s) = surf.iter().find(|s| s.key == m.on) {
                        if let Some(h) = heaps.get_mut(&s.key) {
                            merge_mound(m, s, h);
                            return false;
                        }
                    }
                    m.age < SETTLE * 3
                });

                puffs.truncate(600);
            }
            last_panel = pr;
            cv.clear();

            if was_tree {
                fir.draw(&mut cv, &tree, tick);
                mask_tree(&mut cv, &tree);
            }
            for f in &weather.flakes {
                art::flake(&mut cv, f, last_amount);
            }
            for (i, s) in surf.iter().enumerate() {
                let Some(heap) = heaps.get(&s.key) else {
                    continue;
                };
                if s.y <= MIN_SILL_Y || (s.key != 0 && s.y >= floor) {
                    continue;
                }
                let radius = if s.key == 0 || IsZoomed(s.key as H) != 0 {
                    0.
                } else {
                    (8. * GetDpiForWindow(s.key as H).max(96) as f32 / 96.).min(24.)
                };
                cv.mark(s.l, s.y - MAXH, s.r, s.y + radius + 1.0);
                for x in s.l.max(0.0) as i32..s.r.min(sw) as i32 {
                    let v = depth(s, heap, x as f32);
                    if v < 0.15 || !visible(&surf, i, x as f32) {
                        continue;
                    }
                    let base = s.y + corner_drop(s, x as f32, radius);
                    let top = base - v;
                    for y in (top.floor() as i32).max(0)
                        ..(base.ceil() as i32 + i32::from(s.key != 0)).min(floor as i32)
                    {
                        let color = art::grain(x - s.l as i32, y - s.y as i32);
                        cv.blend(
                            x,
                            y,
                            color,
                            (y as f32 + 1.0 - top).min(1.0) * (v / 1.35).min(1.0),
                        );
                    }
                }
            }

            for m in &mounds {
                if let Some((i, s)) = surf.iter().enumerate().find(|(_, s)| s.key == m.on) {
                    if visible(&surf, i, m.x) {
                        if let Some(h) = heaps.get(&m.on) {
                            m.draw(&mut cv, s, h);
                        }
                    }
                }
            }
            for raw in &balls {
                let b = &transform(raw);
                art::snowball(&mut cv, b);
                if b.top {
                    if let Some(head) = balls.iter().find(|h| h.under == b.id && !h.top) {
                        art::twigs(
                            &mut cv,
                            &Ball {
                                join: head.join,
                                ..*b
                            },
                        );
                    }
                }
                if b.level > 0 && !b.top {
                    let appear = if b.join == 0 {
                        1.0
                    } else {
                        ease((b.join as f32 - 19.0) / 19.0)
                    };
                    if appear > 0.08 {
                        art::face(
                            &mut cv,
                            &Ball {
                                r: b.r * appear,
                                ..*b
                            },
                            tick,
                            weather.wind,
                        );
                    }
                    if b.style >= 6 && appear > 0.88 {
                        hat(&mut cv, b.x, b.y, b.r, (b.style - 6) % 5);
                    }
                }
            }
            for s in &slips {
                s.draw(&mut cv, floor);
            }
            for p in &puffs {
                cv.disc(
                    p.x,
                    p.y,
                    p.size * ease(p.life as f32 / if p.size > 2.0 { 16. } else { 7. }),
                    0xF2F5FA,
                    (p.life as f32 / 8.0).min(0.95),
                );
            }

            for &r in &masks {
                cv.mask(r);
            }
            if !frozen {
                targets.update(&balls, &masks);
            }
            let size = Pt { x: w, y: h };
            let zero = Pt { x: 0, y: 0 };
            let blend = Blend {
                op: 0,
                flags: 0,
                alpha: 255,
                format: 1,
            };
            UpdateLayeredWindow(win, null_mut(), &zero, &size, dc, &zero, 0, &blend, 2);
            // Reduce full-screen copies when only the slow snowfall is moving.
            let busy = panel.moving()
                || rolling.is_some()
                || start < active_until
                || balls.iter().any(|b| b.join > 0 && b.join < 42)
                || !slips.is_empty()
                || puffs.len() > 10
                || balls.iter().any(|b| b.vx.abs() + b.vy.abs() > 0.15)
                || (set.tree && tree.speed.abs() + tree.vx.abs() + tree.vy.abs() > 0.12)
                || mounds.iter().any(|m| m.age < SETTLE * 2);
            let direct = moving || !held.is_empty() || rolling.is_some() || tree.grab.is_some();
            let period = if direct {
                8
            } else if busy {
                16
            } else {
                42
            };
            panel.wait(&mut set, start, period);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partially_covered_panel_keeps_every_exposed_pixel() {
        let p = Rect {
            l: 2,
            t: 2,
            r: 20,
            b: 18,
        };
        let covers = [
            Rect {
                l: 5,
                t: 6,
                r: 16,
                b: 12,
            },
            Rect {
                l: 11,
                t: 0,
                r: 24,
                b: 10,
            },
        ];
        let mut out = Vec::new();
        panel_regions(p, &covers, &mut out);
        for y in 0..20 {
            for x in 0..24 {
                let inside = |r: &Rect| in_rect(r, x as f32, y as f32);
                let expected = inside(&p) && !covers.iter().any(inside);
                assert_eq!(
                    out.iter().filter(|r| inside(r)).count(),
                    usize::from(expected)
                );
            }
        }
        panel_regions(p, &[p], &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn resizing_keeps_ground_profile() {
        let mut bank = vec![2., 10., 6.];
        resize_ground(&mut bank, 16.);
        assert_eq!(bank, [2., 6., 10., 8., 6.]);
        resize_ground(&mut bank, 8.);
        assert_eq!(bank, [2., 10., 6.]);
    }

    #[test]
    fn moving_panel_restores_previous_snow_mask() {
        let (_, mut cv) = unsafe { ui::surface(96, 64) };
        let draw = |cv: &mut Canvas| {
            cv.disc(15., 24., 9., 0xffffff, 1.);
            cv.disc(80., 24., 9., 0xffffff, 1.);
        };
        draw(&mut cv);
        let original = cv.px.to_vec();
        for x in [0, 48] {
            cv.clear();
            draw(&mut cv);
            cv.mask(Rect {
                l: x,
                t: -7,
                r: x + 48,
                b: 98,
            });
            for (i, &pixel) in cv.px.iter().enumerate() {
                let hidden = (x..x + 48).contains(&(i as i32 % 96));
                assert_eq!(pixel, if hidden { 0 } else { original[i] });
            }
        }
    }

    #[test]
    #[ignore = "compare panel masking cost in release mode"]
    fn mask_benchmark() {
        let (_, mut cv) = unsafe { ui::surface(1920, 1080) };
        let panel = Rect {
            l: 736,
            t: 204,
            r: 1184,
            b: 876,
        };
        for i in 0..300 {
            cv.disc(
                (i * 577 % 1920) as f32,
                (i * 311 % 1080) as f32,
                2.,
                0xffffff,
                1.,
            );
        }
        cv.mark(0., 998., 1920., 1032.);
        cv.mark(1630., 821., 1890., 1032.);
        let before = cv.px.to_vec();
        let mut expected = Vec::new();
        for full in [true, false] {
            cv.px.copy_from_slice(&before);
            let now = Instant::now();
            for _ in 0..1000 {
                if full {
                    for y in panel.t..panel.b {
                        let row = y * cv.w;
                        cv.px[(row + panel.l) as usize..(row + panel.r) as usize].fill(0);
                    }
                } else {
                    cv.mask(panel);
                }
                std::hint::black_box(&cv.px);
            }
            println!("full={full}, 1000 masks: {:?}", now.elapsed());
            if full {
                expected = cv.px.to_vec();
            } else {
                assert!(expected == cv.px);
            }
        }
    }

    fn sf(key: usize, l: f32, r: f32, y: f32, bottom: f32) -> Surface {
        Surface {
            key,
            l,
            r,
            y,
            bottom,
        }
    }
    fn scene() -> Vec<Surface> {
        vec![
            sf(1, 100.0, 500.0, 200.0, 600.0),
            sf(2, 0.0, 800.0, 300.0, 700.0),
            sf(0, 0.0, 1920.0, 1032.0, 1032.0),
        ]
    }
    #[test]
    fn ground_stays_visible_under_windows() {
        let mut s = scene();
        s[0].bottom = 1080.0;
        assert!(visible(&s, 2, 300.0));
    }
    #[test]
    fn lower_window_cap_hidden_only_where_covered() {
        let s = scene();
        assert!(!visible(&s, 1, 300.0));
        assert!(visible(&s, 1, 600.0));
    }
    #[test]
    fn window_above_does_not_cover_cap_below_its_bottom() {
        let mut s = scene();
        s[0].bottom = 250.0;
        assert!(visible(&s, 1, 300.0));
    }
    #[test]
    fn maximized_window_has_no_cap() {
        let s = vec![sf(1, 0.0, 1920.0, 0.0, 1032.0)];
        assert!(!visible(&s, 0, 10.0));
    }
    #[test]
    fn fullscreen_detection() {
        let screen = Rect {
            l: 0,
            t: 0,
            r: 1920,
            b: 1080,
        };
        let work = Rect { b: 1032, ..screen };
        assert!(fullscreen_bounds(screen, None, 1920, 1080, false));
        assert!(fullscreen_bounds(screen, Some(screen), 1920, 1080, true));
        assert!(!fullscreen_bounds(work, Some(work), 1920, 1080, true));
        assert!(!fullscreen_bounds(work, Some(work), 1920, 1080, false));
        for c in ["WorkerW", "Progman", "#32769"] {
            assert!(is_desktop(c));
        }
    }
    #[test]
    fn fullscreen_player_uses_visible_area_and_primary_monitor() {
        let frame = Rect {
            l: -8,
            t: -8,
            r: 1928,
            b: 1088,
        };
        let video = Rect {
            l: 0,
            t: 0,
            r: 1920,
            b: 1080,
        };
        assert!(fullscreen_bounds(frame, Some(video), 1920, 1080, true));
        assert!(!fullscreen_bounds(
            frame,
            Some(Rect { t: 32, ..video }),
            1920,
            1080,
            true
        ));
        assert!(!fullscreen_bounds(
            frame,
            Some(Rect { b: 1032, ..video }),
            1920,
            1080,
            true
        ));
        assert!(!fullscreen_bounds(
            Rect {
                l: 1920,
                r: 3840,
                ..video
            },
            None,
            1920,
            1080,
            false
        ));
        assert!(fullscreen_bounds(
            Rect { b: 1079, ..video },
            Some(video),
            1920,
            1080,
            true
        ));
    }
    #[test]
    fn moving_window_is_noticed() {
        let a = sf(1, 0.0, 10.0, 5.0, 9.0);
        assert!(!shifted(&a, &sf(1, 0.0, 10.0, 5.0, 9.0)));
        assert!(shifted(&a, &sf(1, 1.0, 11.0, 5.0, 9.0)));
    }
    #[test]
    fn relax_keeps_volume_and_smooths() {
        let mut h = vec![0.0f32; 21];
        h[10] = 20.0;
        for _ in 0..200 {
            relax(&mut h);
        }
        assert!((h.iter().sum::<f32>() - 20.0).abs() < 0.01);
        assert!(h.windows(2).all(|p| (p[0] - p[1]).abs() <= SLOPE + 0.05));
    }
    #[test]
    fn deposit_is_capped() {
        let mut h = vec![MAXH; 5];
        deposit(&mut h, 2, 9.0);
        assert!(h.iter().all(|v| *v <= MAXH));
    }
    #[test]
    fn ball_grows_with_snow_up_to_limit() {
        assert!(grow(10.0, 20.0) > 10.0);
        assert_eq!(grow(10.0, 0.0), 10.0);
        assert_eq!(grow(27.0, 9999.0), MAXR);
    }
    #[test]
    fn biggest_snowman_is_shorter_than_tree() {
        let stack = MAXR * 2.0 + 2.0 * (MAXR * 2.0 * 0.82);
        assert!(stack + MAXR < TREE_H);
        assert!(MAXR < tree_half(30.0));
    }
    #[test]
    fn taskbar_menu_is_popup() {
        assert!(is_popup_class("Xaml_WindowedPopupClass"));
        assert!(!is_popup_class("Chrome_WidgetWin_1"));
    }
    #[test]
    fn whole_snowman_is_grabbed_by_any_ball() {
        let links = [(1, 0), (2, 1), (3, 2), (4, 0)];
        for id in [1, 2, 3] {
            let mut g = group(&links, id);
            g.sort();
            assert_eq!(g, vec![1, 2, 3]);
        }
        assert_eq!(group(&links, 4), vec![4]);
    }
    #[test]
    fn smoothing_passes_through_points() {
        assert_eq!(smooth(1.0, 5.0, 9.0, 2.0, 0.0), 5.0);
        assert_eq!(smooth(1.0, 5.0, 9.0, 2.0, 1.0), 9.0);
    }
    #[test]
    fn hard_hits_break_soft_do_not() {
        assert!(hit_breaks(9.0, 0.0));
        assert!(hit_breaks(0.0, 14.0));
        assert!(!hit_breaks(3.0, 0.7));
    }
    #[test]
    fn fourth_or_oversized_ball_collapses() {
        assert!(collapses(3, 10.0, 30.0));
        assert!(collapses(1, 45.0, 20.0));
        assert!(!collapses(2, 15.0, 22.0));
        assert!(!collapses(1, 30.0, 30.0));
        assert!(!collapses(0, 60.0, 0.0));
    }
    #[test]
    fn burst_is_limited() {
        let mut p = Vec::new();
        let mut r = Rng(1);
        for _ in 0..30 {
            burst(&mut p, &mut r, 0.0, 0.0, 60.0, 0.0);
        }
        assert!(p.len() <= 600);
    }
    #[test]
    fn snow_band_forgives_shaky_hand() {
        assert!(on_snow(995.0, 1000.0, 10.0));
        assert!(on_snow(970.0, 1000.0, 10.0));
        assert!(on_snow(1006.0, 1000.0, 10.0));
        assert!(!on_snow(900.0, 1000.0, 10.0));
        assert!(!on_snow(999.0, 1000.0, 0.0));
    }
    #[test]
    fn collapse_is_gradual() {
        let mut last = 0.0;
        for i in 0..=SETTLE {
            let k = ease(i as f32 / SETTLE as f32);
            assert!(k >= last && k - last < 0.03);
            last = k;
        }
        assert_eq!(last, 1.0);
    }
    #[test]
    fn mound_profile_is_smooth() {
        assert!((bell(0.0) - 1.0).abs() < 1e-5);
        assert!(bell(1.0).abs() < 1e-5);
        assert!(bell(0.3) > bell(0.6));
        assert_eq!(bell(-0.4), bell(0.4));
    }
    #[test]
    fn crossing_snow_once_makes_no_ball() {
        let mut r = Rub::default();
        for _ in 0..100 {
            assert!(!r.add(8.0));
        }
    }
    #[test]
    fn rubbing_back_and_forth_makes_ball() {
        let mut r = Rub::default();
        for _ in 0..6 {
            assert!(!r.add(8.0));
        }
        let mut made = false;
        for _ in 0..3 {
            made |= r.add(-8.0);
        }
        assert!(made);
    }
    #[test]
    fn long_sweep_there_and_back_makes_no_ball() {
        let mut r = Rub::default();
        for d in [8.0, -8.0, 8.0, -8.0] {
            for _ in 0..150 {
                assert!(!r.add(d));
            }
        }
    }
    #[test]
    fn flakes_spawn_apart() {
        let mut x = 0.0;
        for _ in 0..500 {
            let n = spread(x);
            assert!((n - x).abs() > 0.3);
            x = n;
        }
    }
    #[test]
    fn heap_length_covers_width() {
        let s = sf(1, 0.0, 401.0, 0.0, 1.0);
        assert!(len_of(&s) as f32 * STEP >= 401.0);
    }
}

#[cfg(test)]
mod motion {
    use super::*;
    #[derive(Default)]
    struct World {
        balls: Vec<Ball>,
        mounds: Vec<Mound>,
        puffs: Vec<Puff>,
    }
    impl World {
        fn add(&mut self, x: f32, y: f32, r: f32) -> u32 {
            let id = 1 + self.balls.len() as u32;
            self.balls.push(Ball {
                x,
                y,
                r,
                id,
                on: AIR,
                ..Default::default()
            });
            id
        }
        fn run(&mut self, steps: usize) {
            self.advance(steps, &[]);
        }
        fn advance(&mut self, steps: usize, held: &[(u32, f32, f32)]) {
            let s = [Surface {
                key: 0,
                l: 0.0,
                r: 800.0,
                y: 600.0,
                bottom: 600.0,
            }];
            let mut heaps = HashMap::from([(0, vec![0.0; len_of(&s[0])])]);
            let mut rng = Rng(451);
            for _ in 0..steps {
                step_balls(
                    &mut self.balls,
                    held,
                    &s,
                    &mut heaps,
                    &mut self.mounds,
                    &mut self.puffs,
                    &mut rng,
                    &mut Tree::default(),
                    false,
                    800.0,
                    600.0,
                    100.0,
                    250.0,
                );
            }
        }
    }
    fn made() -> World {
        let mut w = World::default();
        w.add(340., 585., 15.);
        w.run(4);
        w.add(340., 556., 11.);
        release(&mut w.balls, &[(2, 0., 0.)]);
        w.run(65);
        w
    }
    #[test]
    fn carry_across_a_ball_without_breaking() {
        let mut w = made();
        w.add(390., 586., 14.);
        let held = [(1, 0., 0.), (2, 0., -21.)];
        for x in (340..=450).step_by(5) {
            for b in &mut w.balls {
                if b.id != 3 {
                    b.x = x as f32;
                    b.vx = 20.;
                    b.on = AIR;
                }
            }
            w.advance(1, &held);
            assert_eq!(w.balls.len(), 3);
            assert!(w.mounds.is_empty());
        }
        release(&mut w.balls, &held);
        w.run(90);
        assert_eq!(w.balls.len(), 3);
        assert!(w.balls.iter().any(|b| b.under == 1));
    }
    #[test]
    fn hits_from_both_directions() {
        for dir in [-1., 1.] {
            for guided in [true, false] {
                let mut w = made();
                w.add(340. - dir * 72., 588., 12.);
                for _ in 0..80 {
                    let Some(b) = w.balls.iter_mut().find(|p| p.id == 3) else {
                        break;
                    };
                    if guided {
                        drive(b, b.x + dir * 20.);
                    } else {
                        b.vx = dir * 6.;
                    }
                    w.run(1);
                }
                assert_eq!(w.mounds.len(), 1);
                assert!(w.balls.is_empty());
                assert!(w.puffs.len() > 35 && w.mounds[0].pieces.len() == 36);
                assert!(w.puffs.iter().any(|p| p.vy < 0.0));
            }
        }
    }
    #[test]
    fn overhead_at_varied_heights_and_offsets() {
        for y in [525., 425., 190.] {
            for x in [330., 340., 350.] {
                let mut w = made();
                w.add(x, y, 18.);
                w.run(200);
                assert!(w.balls.is_empty(), "at {x},{y}");
                assert_eq!(w.mounds.len(), 1);
                assert!(w.puffs.len() > 30 && w.mounds[0].pieces.len() == 54);
            }
        }
    }
    #[test]
    fn uneven_motion_and_short_stops_keep_the_original_ball() {
        for sign in [-1., 1.] {
            let s = Surface {
                key: 123,
                l: 0.,
                r: 1600.,
                y: 340.,
                bottom: 700.,
            };
            let mut h: Vec<_> = (0..len_of(&s))
                .map(|i| 4.5 + 3.65 * (i as f32 * 0.12).cos())
                .collect();
            let mut mouse = if sign < 0. { 1390. } else { 210. };
            let mut swipe = Sweep::default();
            let first = seed(&s, &mut h, mouse, 1).unwrap();
            let mut balls = vec![first];
            let mut heaps = HashMap::from([(s.key, h)]);
            let mut ps = Vec::new();
            let mut rng = Rng(817);
            for k in 0..10 {
                for d in [
                    2., 0., 0., 0., 9., 0., 3., 0., 51., 8., 17., 0., 0., 0., 0., 0., 0., 0., 0.,
                    12.,
                ] {
                    let dx = d * sign;
                    mouse += dx;
                    let y = 333. + (k as f32 * 1.2).sin() * 6.;
                    let prev = balls[0].r;
                    assert!(swipe.steer(&mut balls[0], mouse, y, dx, 1600.));
                    step_balls(
                        &mut balls,
                        &[],
                        std::slice::from_ref(&s),
                        &mut heaps,
                        &mut vec![],
                        &mut ps,
                        &mut rng,
                        &mut Tree::default(),
                        false,
                        1600.,
                        800.,
                        mouse,
                        y,
                    );
                    assert_eq!(balls.len(), 1);
                    assert_eq!(balls[0].on, 123);
                    assert!(balls[0].r >= prev);
                    assert!((balls[0].x - mouse).abs() < 0.01);
                }
            }
            assert!(balls[0].r > 18.);
            for _ in 0..9 {
                assert!(swipe.steer(&mut balls[0], mouse, 330., 0., 1600.));
            }
            assert!(!swipe.steer(&mut balls[0], mouse, 330., 0., 1600.));
        }
    }
    #[test]
    fn drop_without_waiting_and_equal_third_ball() {
        for dir in [-1., 1.] {
            let mut w = made();
            let head = w.balls[1];
            w.add(head.x - 100. * dir, head.y - 25., head.r);
            let a = &mut w.balls[2];
            move_held(
                a,
                (head.x + 6. * dir, head.y - 24.),
                (-4. * dir, 1.),
                (19. * dir, 2.),
                800.,
                600.,
            );
            assert!((a.x - head.x - 2. * dir).abs() < 0.01);
            release(&mut w.balls, &[(3, -4. * dir, 1.)]);
            assert_eq!(w.balls[2].under, head.id);
            w.run(120);
            assert!(w.mounds.is_empty());
            assert_eq!(w.balls.len(), 3);
            assert_eq!(w.balls[2].level, 2);
        }
    }
    #[test]
    fn tree_enters_from_above_and_rebounds() {
        let mut tree = Tree {
            x: 430.,
            y: -4.,
            vy: 2.,
            bend: -4.,
            ..Default::default()
        };
        let mut hit = false;
        let mut bounced = false;
        for k in 0..520 {
            tree.step(0., 0., 1032., 1920., 0.);
            if k == 60 {
                assert!(tree.y > 0. && tree.y < 600.);
            }
            if tree.y >= 1032. {
                hit = true;
            }
            if hit && tree.y < 1031. {
                bounced = true;
            }
        }
        assert!(hit && bounced);
        assert_eq!(tree.y, 1032.);
        assert_eq!(tree.vy, 0.);
    }
    #[test]
    fn full_snowfall_keeps_an_irregular_sill_and_sheds_on_both_sides() {
        let s = Surface {
            key: 67,
            l: 65.,
            r: 765.,
            y: 160.,
            bottom: 400.,
        };
        let mut heaps = HashMap::from([(s.key, vec![0.; len_of(&s)])]);
        let mut weather = Weather::default();
        let mut rng = Rng(970);
        let mut ps = Vec::new();
        let mut sides = [0, 0];
        for tick in 1..=120 * 300 {
            weather.advance(1., 0.25, 840., 500., &mut rng);
            weather.settle(std::slice::from_ref(&s), &mut heaps, &mut rng, 500., None);
            if tick % 6 == 0 {
                settle_bank(
                    &s,
                    heaps.get_mut(&s.key).unwrap(),
                    tick,
                    [true, true],
                    &mut ps,
                    &mut rng,
                );
                for p in ps.drain(..) {
                    assert!(p.vy > 0.);
                    if p.x < s.l && p.vx < 0. {
                        sides[0] += 1;
                    }
                    if p.x >= s.r && p.vx > 0. {
                        sides[1] += 1;
                    }
                }
            }
        }
        let h = &heaps[&s.key];
        let mean = h.iter().sum::<f32>() / h.len() as f32;
        let min = h.iter().copied().fold(MAXH, f32::min);
        let max = h.iter().copied().fold(0., f32::max);
        println!("5min mean={mean:.1}, min={min:.1}, max={max:.1}, shed={sides:?}");
        assert!(sides.iter().all(|&n| n > 0));
        assert!(mean < 11. && mean > 3. && max - min > 5.);
        assert!(depth(&s, h, s.l) > 0.5 && depth(&s, h, s.r - 1.) > 0.5);
    }
    #[test]
    fn rolling_on_a_long_window_edge() {
        for speed in [2., 6., 14., 24.] {
            let s = Surface {
                key: 1,
                l: 0.,
                r: 1400.,
                y: 370.,
                bottom: 500.,
            };
            let mut h = vec![7.0; len_of(&s)];
            let b = seed(&s, &mut h, 90., 1).unwrap();
            let mut heaps = HashMap::from([(1, h)]);
            let mut balls = vec![b];
            let mut puffs = Vec::new();
            let mut mounds = Vec::new();
            let mut rng = Rng(513);
            let mut mouse = 90.0;
            while mouse < 680.0 {
                mouse += speed;
                let prev = balls[0].r;
                drive(&mut balls[0], mouse);
                step_balls(
                    &mut balls,
                    &[],
                    std::slice::from_ref(&s),
                    &mut heaps,
                    &mut mounds,
                    &mut puffs,
                    &mut rng,
                    &mut Tree::default(),
                    false,
                    1400.,
                    800.,
                    mouse,
                    365.,
                );
                let b = balls[0];
                assert_eq!(b.on, 1);
                assert!(b.r >= prev);
                assert!((mouse - b.x).abs() < 10.0);
            }
            let end = balls[0].x;
            assert!(balls[0].r > 16.0);
            for _ in 0..25 {
                step_balls(
                    &mut balls,
                    &[],
                    std::slice::from_ref(&s),
                    &mut heaps,
                    &mut mounds,
                    &mut puffs,
                    &mut rng,
                    &mut Tree::default(),
                    false,
                    1400.,
                    800.,
                    mouse,
                    365.,
                );
            }
            println!(
                "speed {}px/s: lag {:.2}, coast {:.2}",
                speed * HZ,
                mouse - end,
                balls[0].x - end
            );
            assert!(balls[0].x > end + 5.0);
        }
    }
    #[test]
    fn follow_on_every_window_move() {
        let mut a = Surface {
            key: 5,
            l: 20.,
            r: 500.,
            y: 128.,
            bottom: 500.,
        };
        let mut balls = [
            Ball {
                on: 5,
                x: 82.,
                y: 104.,
                ..Default::default()
            },
            Ball {
                x: 100.,
                ..Default::default()
            },
        ];
        for k in 1..=120 {
            let z = Surface {
                key: 5,
                l: 20. + k as f32,
                r: 500. + k as f32,
                y: 128. + k as f32,
                bottom: 500. + k as f32,
            };
            follow_window(&a, &z, &mut balls, &mut []);
            assert_eq!(balls[0].x - z.l, 62.);
            assert_eq!(balls[0].y - z.y, -24.);
            assert_eq!(balls[1].x, 100.);
            a = z;
        }
    }
    #[test]
    fn fast_diagonal_drag_and_release() {
        for dir in [-1., 1.] {
            let mut w = World::default();
            w.add(340., 583., 17.);
            w.run(4);
            w.add(340. - 70. * dir, 490., 13.);
            let held = [(2, 0., 0.)];
            for k in 0..=10 {
                let b = w.balls.iter_mut().find(|b| b.id == 2).unwrap();
                move_held(
                    b,
                    (340. - dir * (70. - 7. * k as f32), 490. + 7. * k as f32),
                    (0., 0.),
                    (22. * dir, 22.),
                    800.,
                    600.,
                );
                w.advance(1, &held);
                assert_eq!(w.balls.len(), 2);
                assert!(w.puffs.is_empty());
            }
            release(&mut w.balls, &held);
            w.run(60);
            assert_eq!(w.balls[1].under, 1);
        }
    }
    #[test]
    fn low_stack_landing_sends_powder_sideways() {
        let mut w = made();
        // World retains particles between ticks. Isolate the landing from assembly.
        w.puffs.clear();
        for b in &mut w.balls {
            b.y -= 28.;
            b.on = AIR;
        }
        w.run(42);
        assert_eq!(w.balls.len(), 2);
        assert_eq!(w.balls[1].under, 1);
        assert!(!w.puffs.is_empty() && w.puffs.len() <= 12);
        assert!(w
            .puffs
            .iter()
            .all(|p| p.vy.abs() < 0.8 && (p.x - 340.) * p.vx > 0.));
    }
    #[test]
    fn high_windows_catch_real_flakes() {
        for y in [1., 4., 12., 21., 43.] {
            let s = Surface {
                key: 3,
                l: 0.,
                r: 400.,
                y,
                bottom: 420.,
            };
            let mut heaps = HashMap::from([(3, vec![0.; len_of(&s)])]);
            let mut weather = Weather::default();
            let mut rng = Rng(177);
            for _ in 0..120 * 14 {
                weather.advance(0.8, 0.1, 400., 700., &mut rng);
                weather.settle(std::slice::from_ref(&s), &mut heaps, &mut rng, 700., None);
            }
            assert!(heaps[&3].iter().sum::<f32>() > 1.);
            assert!(depth(&s, &heaps[&3], 124.) <= y);
        }
    }
    #[test]
    fn bottom_contact_is_stable_before_and_after_release() {
        let mut a = [Ball {
            id: 1,
            r: 18.,
            ..Default::default()
        }];
        let held = [(1, 0., 0.)];
        for y in 550..650 {
            move_held(&mut a[0], (300., y as f32), (0., 0.), (0., 22.), 800., 600.);
            floor_contact(&mut a, &held, 600., &[11.; 201]);
            assert_eq!(a[0].y, (y as f32).min(571.));
        }
        release(&mut a, &held);
        assert_eq!(a[0].y, 571.);
        assert_eq!(a[0].vy, 0.);
    }
    #[test]
    fn dragged_tree_parts_the_snow() {
        let mut t = Tree {
            x: 400.,
            y: 300.,
            vy: 9.,
            scale: 1.4,
            ..Default::default()
        };
        let mut h = [10.; 201];
        let mut ps = vec![];
        let mut rng = Rng(713);
        for _ in 0..300 {
            t.step(0., 0., 600., 800., 0.);
            pack_base(&t, 600., &mut h, &mut ps, &mut rng);
        }
        assert_eq!(h[100], 8.);
        assert!(h[93] > 10. && h[107] > 10. && !ps.is_empty());
    }
    #[test]
    fn tree_base_keeps_an_unbroken_layer() {
        let mut rng = Rng(14);
        let s = Surface {
            key: 0,
            l: 0.,
            r: 800.,
            y: 600.,
            bottom: 600.,
        };
        for scale in [0.65, 1.35, 2.2] {
            let t = Tree {
                x: 401.5,
                y: 600.,
                scale,
                ..Tree::default()
            };
            for snow in [0., 2., 7.5, 12., 26.] {
                let mut h = vec![snow; len_of(&s)];
                let mut ps = Vec::new();
                for _ in 0..400 {
                    pack_base(&t, 600., &mut h, &mut ps, &mut rng);
                }
                for x in 370..435 {
                    assert!(depth(&s, &h, x as f32) >= snow.min(8.) - 0.1);
                }
                if snow <= 8. {
                    assert!(h.iter().all(|&v| v == snow));
                }
            }
        }
    }
    #[test]
    fn drag_one_ball_through_the_base() {
        let mut w = made();
        w.add(319., 586., 13.);
        w.balls[2].vx = 4.;
        w.advance(1, &[(3, 0., 0.)]);
        assert_eq!(w.mounds.len(), 1);
        assert!(w.balls.is_empty());
    }
    #[test]
    fn sideways_impact_on_deep_snow_still_builds_a_visible_drift() {
        let mut w = made();
        for b in &mut w.balls {
            b.y -= 19.;
        }
        w.add(319., 567., 13.);
        w.balls[2].vx = 4.;
        let s = Surface {
            key: 0,
            l: 0.,
            r: 800.,
            y: 600.,
            bottom: 600.,
        };
        let mut heaps = HashMap::from([(0, vec![19.; len_of(&s)])]);
        step_balls(
            &mut w.balls,
            &[(3, 0., 0.)],
            std::slice::from_ref(&s),
            &mut heaps,
            &mut w.mounds,
            &mut w.puffs,
            &mut Rng(713),
            &mut Tree::default(),
            false,
            800.,
            600.,
            319.,
            567.,
        );
        assert!(w.balls.is_empty());
        let m = &w.mounds[0];
        assert!(m.high >= 30.);
        let h = heaps.get_mut(&0).unwrap();
        merge_mound(m, &s, h);
        assert!(depth(&s, h, 340.) >= 30.);
        let before = h.iter().sum::<f32>();
        assert!(seed(&s, h, 340., 4).is_some());
        assert!(before > h.iter().sum::<f32>());
    }
    #[test]
    fn corner_clearance() {
        let s = Surface {
            key: 9,
            l: 20.,
            r: 370.,
            y: 70.,
            bottom: 100.,
        };
        assert!(corner_drop(&s, 20., 8.) > 4.);
        assert_eq!(corner_drop(&s, 20., 8.), corner_drop(&s, 369., 8.));
        assert_eq!(corner_drop(&s, 29., 8.), 0.);
        let h = vec![7.; len_of(&s)];
        assert!(depth(&s, &h, 20.) > 3. && depth(&s, &h, 369.) > 3.);
    }
    #[test]
    fn lift_and_rejoin() {
        let mut w = World::default();
        w.add(200., 584., 16.);
        w.run(6);
        w.add(207., 542., 12.);
        for _ in 0..2 {
            release(&mut w.balls, &[(2, 0., 0.)]);
            let first = transform(&w.balls[1]);
            w.run(15);
            let mid = transform(&w.balls[1]);
            w.run(60);
            assert!(first.y < mid.y && mid.y < w.balls[1].y);
            assert!(w.balls[0].top && w.balls[1].under == 1 && w.balls[1].join >= 40);
            detach(&mut w.balls[1]);
            w.balls[1].y = 542.;
            w.balls[1].x = 207.;
            assert_eq!(w.balls[1].level, 0);
            w.balls[0].top = false;
        }
    }
    #[test]
    fn heavy_fall_then_roll_from_mound() {
        let mut w = World::default();
        w.add(340., 585., 15.);
        w.run(6);
        w.add(340., 556., 11.);
        release(&mut w.balls, &[(2, 0., 0.)]);
        w.run(80);
        assert_eq!(w.balls[1].level, 1);
        w.add(340., 268., 18.);
        w.run(150);
        assert!(w.balls.is_empty(), "{} left", w.balls.len());
        assert_eq!(w.mounds.len(), 1);
        assert_eq!(w.mounds[0].part_count, 3);
        let s = Surface {
            key: 0,
            l: 0.,
            r: 800.,
            y: 600.,
            bottom: 600.,
        };
        let mut h = vec![0.; len_of(&s)];
        merge_mound(&w.mounds[0], &s, &mut h);
        let old = h.iter().sum::<f32>();
        let b = seed(&s, &mut h, 340., 4).unwrap();
        assert!(b.r >= 6.0 && h.iter().sum::<f32>() < old);
    }
    #[test]
    fn single_pass_and_brush() {
        let mut g = Gesture::default();
        let mut sweep = Sweep::default();
        let s = Surface {
            key: 7,
            l: 0.,
            r: 800.,
            y: 300.,
            bottom: 600.,
        };
        let mut h = vec![10.; len_of(&s)];
        let mut rng = Rng(601);
        let mut ps = vec![];
        let mut count = 0;
        for i in 0..200 {
            let x = 100. + i as f32 * 2.;
            g.track(true, false);
            if g.ready() {
                brush(&s, &mut h, x, 2., &mut ps, &mut rng);
                if sweep.update(Some(s.key), 2., 0.) && seed(&s, &mut h, x, 1).is_some() {
                    g.commit();
                    count += 1;
                }
            }
            if i == 10 {
                assert_eq!(count, 0);
                assert!(!ps.is_empty());
                assert!(h[27] < 10.);
            }
        }
        assert_eq!(count, 1);
        for _ in 0..14 {
            g.track(false, false);
        }
        assert!(g.ready());
        let old = h[27];
        deposit(&mut h, 27, 1.0);
        assert!(h[27] > old);
    }
    #[test]
    fn manual_pause_keeps_last_frame() {
        assert_eq!(freeze(true, false), (true, false));
        assert_eq!(freeze(false, false), (false, false));
        assert_eq!(freeze(false, true), (true, true));
    }
    #[test]
    fn fall_at_97_percent_and_window_cap() {
        let mut w = Weather::default();
        let mut rng = Rng(901);
        let s = [
            Surface {
                key: 11,
                l: 150.,
                r: 1050.,
                y: 350.,
                bottom: 740.,
            },
            Surface {
                key: 0,
                l: 0.,
                r: 1920.,
                y: 1032.,
                bottom: 1032.,
            },
        ];
        let mut heaps =
            HashMap::from([(11, vec![0.; len_of(&s[0])]), (0, vec![0.; len_of(&s[1])])]);
        let mut first = false;
        for tick in 1..=120 * 80 {
            w.advance(0.97, 0.25, 1920., 1080., &mut rng);
            w.settle(&s, &mut heaps, &mut rng, 1032., None);
            if tick % 6 == 0 {
                relax(heaps.get_mut(&11).unwrap());
            }
            if tick == 240 {
                assert!((1..=3).contains(&w.flakes.len()));
                assert!(heaps[&11].iter().all(|x| *x == 0.));
            }
            let h = &heaps[&11];
            if !first && h.iter().any(|v| *v > 0.) {
                assert!(h.iter().all(|v| *v < 1.5));
                first = true;
            }
        }
        let h = &heaps[&11];
        let avg = h.iter().sum::<f32>() / h.len() as f32;
        let peak = h.iter().copied().fold(0.0f32, f32::max);
        assert!(first && avg > 4.0 && peak > avg + 0.8 && peak <= MAXH);
        println!("window after 80s: mean {avg}, peak {peak}");
    }
    #[test]
    fn tree_size_and_occlusion() {
        let mut tree = Tree {
            x: 250.,
            y: 380.,
            scale: 2.2,
            ..Default::default()
        };
        assert!(tree.hit(250., 160.));
        let mut fir = art::Fir::new();
        let mut cv = Canvas {
            px: Box::leak(vec![0u32; 500 * 400].into_boxed_slice()),
            w: 500,
            h: 400,
            dirty: vec![],
        };
        tree.covers.push(Rect {
            l: 250,
            r: 500,
            t: 0,
            b: 400,
        });
        assert!(!tree.hit(250., 160.));
        fir.draw(&mut cv, &tree, 4);
        mask_tree(&mut cv, &tree);
        assert!(cv
            .px
            .chunks(500)
            .all(|row| row[250..].iter().all(|p| *p == 0)));
        assert!(cv.px.iter().any(|p| *p != 0));
        cv.clear();
        assert!(cv.px.iter().all(|p| *p == 0));
        tree.covers.clear();
        tree.scale = 0.65;
        assert!(!tree.hit(250., 160.));
        fir.draw(&mut cv, &tree, 16);
        cv.clear();
        assert!(cv.px.iter().all(|p| *p == 0));
    }

    #[test]
    fn building_and_overloading() {
        let mut w = World::default();
        w.add(320.0, 585.0, 15.0);
        w.run(3);
        for (n, r) in [(1, 13.0), (2, 11.0), (3, 9.0)] {
            let last = *w.balls.last().unwrap();
            let id = w.add(last.x + 3.5, last.y - last.r - r - 3.0, r);
            release(&mut w.balls, &[(id, 0.0, 0.0)]);
            w.run(160);
            if n < 3 {
                assert_eq!(w.balls.len(), n + 1);
                assert_eq!(w.balls[n].level, n as u8);
                assert_eq!(w.balls[n].style, (n - 1) as u32);
                assert!(w.balls[n - 1].top && !w.balls[n].top);
                assert!((w.balls[n].x - 320.0).abs() < 0.01);
                assert!(w.balls[n].look_x < -0.3);
            }
        }
        assert!(w.balls.is_empty());
        assert_eq!(w.mounds.len(), 1);
        assert_eq!(w.mounds[0].part_count, 4);
        assert!(!w.puffs.is_empty());
    }
    #[test]
    fn hard_fall_versus_low_drop() {
        let mut w = World::default();
        w.add(150.0, 300.0, 13.0);
        w.add(550.0, 551.0, 14.0);
        w.run(180);
        assert_eq!(w.balls.len(), 1);
        assert_eq!(w.balls[0].x, 550.0);
        assert!(!w.puffs.is_empty());
    }
    #[test]
    fn collisions_break_both_only_at_speed() {
        for speed in [2.0, 10.0] {
            let mut w = World::default();
            w.add(200.0, 586.0, 14.0);
            w.add(231.0, 586.0, 14.0);
            w.balls[0].vx = speed;
            w.run(14);
            if speed > 7.0 {
                assert!(w.balls.is_empty());
                assert!(w.puffs.len() > 40);
            } else {
                assert_eq!(w.balls.len(), 2);
                assert!(w.balls[1].x > 231.0);
            }
        }
    }
}

#[cfg(test)]
mod weather_tests {
    use super::*;
    #[test]
    fn gentle_start_and_bounded_drift() {
        let mut w = Weather::default();
        let mut rng = Rng(42);
        for n in 1..=2400 {
            w.advance(0.4, 0.25, 1920.0, 1080.0, &mut rng);
            if n == 240 {
                assert!(w.flakes.len() <= 2);
            }
            assert!(w.flakes.iter().all(|f| (0.0..1920.0).contains(&f.x)
                && f.vy > 0.0
                && f.vy < 2.7
                && f.vx.abs() < 2.0));
        }
        assert!((65..=120).contains(&w.flakes.len()));
        assert!(w.flakes.iter().any(|f| f.vx > 0.0));
        assert!(w.flakes.iter().any(|f| f.vx < 0.0));
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn fullscreen_video_window_and_controls() {
    unsafe {
        extern "system" {
            fn DestroyWindow(h: H) -> i32;
        }
        SetProcessDPIAware();
        let (w, h) = (GetSystemMetrics(0), GetSystemMetrics(1));
        // Untitled borderless player without focus, plus a small floating
        // control. One alpha unit keeps this desktop test unobtrusive.
        let create = |width, height| {
            let win = CreateWindowExW(
                0x08080088,
                wide("STATIC").as_ptr(),
                null(),
                0x80000000,
                (w - width) / 2,
                (h - height) / 2,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!win.is_null());
            SetLayeredWindowAttributes(win, 0, 1, 2);
            ShowWindow(win, 8);
            win
        };
        let player = create(w, h);
        let controls = create(220, 48);
        let mut windows = Vec::new();
        let full = fullscreen_on_primary(w, h, [null_mut(); 3], &mut windows);
        let ignored = fullscreen_on_primary(w, h, [player, controls, null_mut()], &mut windows);
        SetWindowPos(player, -1, 0, 0, w, h - 48, 0x10);
        let after = fullscreen_on_primary(w, h, [null_mut(); 3], &mut windows);
        DestroyWindow(controls);
        DestroyWindow(player);
        assert!(full);
        assert_eq!(after, ignored);
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn minimize_real_window() {
    unsafe {
        extern "system" {
            fn DestroyWindow(h: H) -> i32;
        }
        let win = CreateWindowExW(
            0x08000008,
            wide("STATIC").as_ptr(),
            wide("SnowRust test").as_ptr(),
            0x00cf0000,
            420,
            4,
            318,
            122,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!win.is_null());
        let key = win as usize;
        ShowWindow(win, 4);
        let before = scan(null_mut(), 1920., 1032.);
        ShowWindow(win, 7);
        let iconic = IsIconic(win) != 0;
        let after = scan(null_mut(), 1920., 1032.);
        DestroyWindow(win);
        let i = before.iter().position(|s| s.key == key).unwrap();
        assert!(iconic && !after.iter().any(|s| s.key == key));
        let s = &before[i];
        let mut heaps = HashMap::from([(key, vec![5.; len_of(s)])]);
        let mut drops = vec![];
        remove_sill(
            &before,
            i,
            &mut heaps,
            &mut drops,
            &mut Rng(525),
            1920.,
            true,
        );
        println!("DWM top={} falling groups={}", s.y, drops.len());
        assert!(s.y > 0. && s.y < 22. && !drops.is_empty() && heaps.is_empty());
    }
}
