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
mod physics;
mod ui;
use art::draw_tree;
use physics::*;
type H = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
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
    fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SystemParametersInfoW(a: u32, p: u32, v: *mut c_void, f: u32) -> i32;
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn SetProcessDPIAware() -> i32;
    fn SetWindowLongW(h: H, i: i32, v: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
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
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: H, flags: u32) -> H;
    fn GetProcAddress(module: H, name: *const u8) -> H;
    fn GetCurrentProcess() -> H;
    fn CloseHandle(h: H) -> i32;
    fn SetPriorityClass(p: H, c: u32) -> i32;
    fn CreateMutexW(a: H, own: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
}

const STEP: f32 = 4.0;
const MAXH: f32 = 22.0;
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
        let a = a.min(1.0);
        let p = &mut self.px[(y * self.w + x) as usize];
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
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
}

struct Mound {
    x: f32,
    on: usize,
    half: f32,
    high: f32,
    age: u32,
    parts: Vec<Ball>,
}
#[derive(Clone, Copy, Default)]
struct Ball {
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
        if cloaked != 0
            || matches!(
                class_of(h).as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd"
            )
            || is_popup_class(&class_of(h))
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
        || (s[i].y > MAXH
            && !s[..i]
                .iter()
                .any(|w| x >= w.l && x < w.r && y >= w.y && y < w.bottom))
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

fn is_fullscreen(r: Rect, w: i32, h: i32, zoomed: bool, class: &str) -> bool {
    !zoomed && r.l <= 0 && r.t <= 0 && r.r >= w && r.b >= h && !is_desktop(class)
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

fn collapses(level: u8, r: f32, under: f32) -> bool {
    level >= 3 || (level >= 1 && r > 9.5 && r > under * 1.3)
}

fn burst(puffs: &mut Vec<Puff>, rng: &mut Rng, x: f32, y: f32, r: f32, vx: f32) {
    for _ in 0..(r * 1.9) as usize + 8 {
        let a = rng.f() * 6.2832;
        let v = 0.8 + rng.f() * 4.1;
        puffs.push(Puff {
            x: x + a.cos() * r * 0.6 * rng.f(),
            y: y + a.sin() * r * 0.6 * rng.f(),
            vx: a.cos() * v + vx * 0.25,
            vy: a.sin() * v - 2.0,
            life: 25 + (rng.f() * 30.0) as u8,
        });
    }
    let extra = puffs.len().saturating_sub(600);
    puffs.drain(..extra);
}

const SINK: u32 = 145;
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn on_snow(y: f32, base: f32, h: f32) -> bool {
    h > 1.15 && y < base + 10.0 && y >= base - 40.0
}

const SNOW: u32 = 0xE8E8E8;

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
    for b in balls.iter_mut() {
        b.top = false;
    }
    let mut before = [0.0f32; 40];
    for (i, b) in balls.iter().enumerate() {
        before[i] = b.x;
    }
    let mut broken: Vec<u32> = Vec::new();
    let mut fallen: Vec<u32> = Vec::new();

    for a in balls.iter().filter(|a| held.iter().any(|g| g.0 == a.id)) {
        for o in balls.iter().filter(|o| !held.iter().any(|g| g.0 == o.id)) {
            if impact_breaks(a, o) {
                broken.push(a.id);
                broken.push(o.id);
            }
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
            if tree_enabled && tree.impact(&mut b, true) {
                broken.push(b.id);
            }
            balls[n] = b;
            continue;
        }
        let (was_x, was_y, was_on) = (b.x, b.y, b.on);
        let stacked = b.under != 0;
        if stacked {
            b.vx = 0.0;
        }
        b.vy = (b.vy + 0.94 * DT).min(25.0);
        b.x += b.vx * DT;
        b.y += b.vy * DT;
        if tree_enabled && tree.impact(&mut b, false) {
            broken.push(b.id);
        }
        if b.x < b.r || b.x > sw - b.r {
            if b.vx.abs() > 16.0 {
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
                    .filter(|m| m.on == s.key && m.age > SINK && (x - m.x).abs() < m.half)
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
        for k in 0..n {
            let o = balls[k];
            if broken.contains(&o.id) {
                continue;
            }
            if held.iter().any(|g| g.0 == o.id) {
                continue;
            }
            let (ox, oy, sum) = (b.x - o.x, b.y - o.y, b.r + o.r);
            if impact_breaks(&b, &o) {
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
                    balls[k].x -= push * (1.0 - share);
                    if (b.vx - o.vx) * ox < 0.0 {
                        let impulse = (b.vx - o.vx) * 1.16;
                        b.vx -= impulse * share;
                        balls[k].vx += impulse * (1.0 - share);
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
            || (support.is_none() && was_on == on && b.vy >= 0.0 && b.y >= target - 1.6)
            || (support.is_some() && b.y >= target - 0.6 && b.vy >= 0.0)
        {
            if b.vy > 6.0 {
                for i in 0..10 {
                    let a = i as f32 / 9.0 - 0.5;
                    puffs.push(Puff {
                        x: b.x + a * b.r * 1.6,
                        y: target + b.r - 2.0,
                        vx: a * b.vy * 0.5,
                        vy: -rng.f() * b.vy * 0.25,
                        life: 30,
                    });
                }
            }
            if let Some(k) = support {
                if level != b.level && b.style < 6 {
                    b.style = if level == 2 { 1 } else { 0 };
                }
                balls[k].top = true;
                b.under = balls[k].id;
                if collapses(level, b.r, balls[k].r) {
                    fallen.push(b.id);
                }
                let carried = balls[k].x - before[k];
                b.x += carried + (balls[k].x - b.x) * 0.065;
                b.vx = 0.0;
                b.vy = balls[k].vy;
            } else {
                let distance = (b.x - was_x).abs().min(b.vx.abs() * DT);
                if was_on == on && b.level == 0 && distance > 0.0 {
                    if let (Some(s), Some(h)) =
                        (surf.iter().find(|s| s.key == on), heaps.get_mut(&on))
                    {
                        let previous = b.r;
                        let old_depth = depth(s, h, b.x);
                        collect_snow(&mut b, s, h, distance);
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
                        b.vx *= (previous / b.r).powi(2);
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
        for part in &parts {
            powder_spray(puffs, rng, part.x, part.y, part.vx, part.r * 1.6);
        }
        mounds.push(Mound {
            x: root.x,
            on: root.on,
            half: (size * 1.3).clamp(38.0, 105.0),
            high: (size * 0.5).clamp(17.0, 43.0),
            age: 0,
            parts,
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
fn main() {
    unsafe {
        let name = wide("ClaudeSnowRust"); // Preserve the single-instance lock used in v6.
        let mutex = CreateMutexW(null_mut(), 1, name.as_ptr());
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
        let (w, h) = (GetSystemMetrics(0), GetSystemMetrics(1));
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
        let dc = CreateCompatibleDC(null_mut());
        let bmi = Bmi {
            size: 40,
            w,
            h: -h,
            planes: 1,
            bits: 32,
            comp: 0,
            img: 0,
            x: 0,
            y: 0,
            used: 0,
            imp: 0,
            colors: 0,
        };
        let mut bits: *mut u32 = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, 0, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            return;
        }
        SelectObject(dc, bmp);
        let mut cv = Canvas {
            px: std::slice::from_raw_parts_mut(bits, (w * h) as usize),
            w,
            h,
            dirty: Vec::new(),
        };
        ShowWindow(win, 8);

        let (sw, sh) = (w as f32, h as f32);
        let mut rng = Rng(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos() | 1));
        let mut weather = Weather::default();
        let mut clock = Clock::default();
        let mut tree = Tree {
            x: 0.82 * sw,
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
        let mut last = Instant::now();
        let mut pointer_ready = false;
        let mut frame = 0u32;
        let mut active_until = Instant::now();
        let mut rolling = None::<u32>;
        let (mut was_l, mut was_r, mut hidden) = (false, false, false);
        let mut floor = floor;
        let mut full_since: Option<Instant> = None;
        let mut was_key = false;
        let mut menus: Vec<Rect> = Vec::new();
        let mut still: HashMap<usize, Instant> = HashMap::new();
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
            tree_x: 0.82,
        };

        loop {
            let start = Instant::now();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                DispatchMessageW(&msg);
            }
            let down = |k: i32| GetAsyncKeyState(k) < 0;
            if down(0x11) && down(0x12) && down(0x51) {
                return;
            }
            if !panel.update(&mut set) || set.quit {
                return;
            }
            if set.clear {
                set.clear = false;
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
            let mut fr = Rect::default();
            let full = !fg.is_null()
                && fg != win
                && GetWindowRect(fg, &mut fr) != 0
                && is_fullscreen(fr, w, h, IsZoomed(fg) != 0, &class_of(fg));
            if !full {
                full_since = None;
            } else if full_since.is_none() {
                full_since = Some(Instant::now());
            }

            let key = down(0x11) && down(0x12) && down(0x53);
            if key && !was_key {
                set.paused = !set.paused;
            }
            was_key = key;
            let hide =
                set.paused || full_since.map_or(false, |t| t.elapsed() > Duration::from_secs(2));
            if hide != hidden {
                hidden = hide;
                ShowWindow(win, if hide { 0 } else { 8 });
            }
            if hidden {
                pointer_ready = false;
                held.clear();
                rolling = None;
                sweep = Sweep::default();
                rub.reset();
                tree.grab = None;
                rub.reset();
                thread::sleep(Duration::from_millis(
                    if GetForegroundWindow() == panel.win {
                        30
                    } else {
                        200
                    },
                ));
                continue;
            }
            if frame % 6 == 0 {
                menus = popups(win, w, h);
            }
            if frame % 15 == 0 {
                if menus.is_empty() {
                    SetWindowPos(win, -1, 0, 0, 0, 0, 0x13);
                }
                if (GetSystemMetrics(0), GetSystemMetrics(1)) != (w, h) && full_since.is_none() {
                    CloseHandle(mutex);
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    return;
                }

                let mut wa = Rect::default();
                if SystemParametersInfoW(0x30, 0, &mut wa as *mut _ as *mut c_void, 0) != 0 {
                    floor = wa.b as f32;
                }
            }

            let mut new = scan(win, sw, floor);
            if !set.on_windows {
                new.retain(|s| s.key == 0);
            }
            for z in &new {
                if let Some(a) = surf.iter().find(|a| a.key == z.key) {
                    if shifted(a, z) {
                        if z.key != 0 {
                            still.insert(z.key, Instant::now());
                        }
                        for b in balls.iter_mut().filter(|b| b.on == z.key) {
                            b.x += z.l - a.l;
                            b.y += z.y - a.y;
                        }
                        for m in mounds.iter_mut().filter(|m| m.on == z.key) {
                            m.x += z.l - a.l;
                        }
                    }
                }
            }
            surf = new;

            heaps.retain(|k, _| *k == 0 || IsWindow(*k as H) != 0);
            still.retain(|_, t| t.elapsed() < Duration::from_millis(250));
            for s in &surf {
                let heap = heaps.entry(s.key).or_default();
                heap.resize(len_of(s), 0.0);
            }
            if set.tree != was_tree {
                tree = Tree {
                    x: set.tree_x * sw,
                    y: floor,
                    ..Tree::default()
                };
            }
            was_tree = set.tree;
            let mut m = Pt { x: 0, y: 0 };
            GetCursorPos(&mut m);
            let mouse = (m.x as f32, m.y as f32);
            let (l, r) = (down(1), down(2));
            if l || r || (mouse != (cur_x, cur_y) && (mouse.1 > floor - 100.0 || !balls.is_empty())) {
                active_until = start + Duration::from_millis(450);
            }
            if !pointer_ready {
                (cur_x, cur_y) = mouse;
                pointer_ready = true;
                was_l = l;
                was_r = r;
            }
            // Interpolate pointer travel across fixed substeps to avoid launch impulses at low FPS.
            let steps = clock.steps(elapsed);
            for step in 0..steps {
                tick = tick.wrapping_add(1);
                let remaining = (steps - step) as f32;
                let (dx, dy) = ((mouse.0 - cur_x) / remaining, (mouse.1 - cur_y) / remaining);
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
                    for s in &surf {
                        if let Some(heap) = heaps.get_mut(&s.key) {
                            relax(heap);
                            // Conservative low-pass diffusion rounds deposited edges without erasing tracks.
                            let mut left = 0.0;
                            for i in 0..heap.len().saturating_sub(1) {
                                let right = (heap[i + 1] - heap[i]) * 0.014;
                                heap[i] += right - left;
                                left = right;
                            }
                            if let Some(last) = heap.last_mut() {
                                *last -= left;
                            }
                        }
                    }
                }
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
                let blocked = menus
                    .iter()
                    .any(|q| m.x >= q.l && m.x < q.r && m.y >= q.t && m.y < q.b);
                let over = if blocked {
                    None
                } else {
                    balls.iter().rposition(|b| {
                        (b.x - mx).powi(2) + (b.y - my).powi(2) <= (b.r + 0.8).powi(2)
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
                if r && !was_r && !l {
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
                    if let Some(i) = over.filter(|_| solid) {
                        let links: Vec<_> = balls.iter().map(|b| (b.id, b.under)).collect();
                        let ids = if down(0x10) {
                            balls[i].under = 0;
                            balls[i].level = 0;
                            balls[i].top = false;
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
                if !l {
                    if was_l {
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
                let sweeping = (!l || sweep.pressed)
                    && !r
                    && !blocked
                    && !over_tree
                    && held.is_empty()
                    && dx.abs() <= 42.0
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
                                    && (b.x - mx).abs() <= b.r + 1.5
                                    && (my - b.y).abs() <= b.r + 3.0
                            })
                            .map(|b| b.id);
                    }
                    let swept = sweep.update(contact.map(|(i, _)| surf[i].key), dx, dy);
                    if let Some((i, _)) = snow {
                        off = 0;
                        let s = &surf[i];
                        let rubbed = rub.add(dx);
                        if rolling.is_none() && (swept || rubbed) && balls.len() < 40 {
                            if let Some(h) = heaps.get_mut(&s.key) {
                                if let Some(mut b) = seed(s, h, mx, next_id + 1) {
                                    b.vx = (dx / DT * 0.54).clamp(-7.0, 7.0);
                                    powder_spray(&mut puffs, &mut rng, b.x, b.y, b.vx, 17.0);
                                    next_id += 1;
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
                    if b.on != AIR
                        && !b.top
                        && b.level == 0
                        && (mx - b.x).abs() < 118.0
                        && (my - b.y).abs() < b.r + 24.0
                    {
                        if sweep.pressed && my < b.y - b.r - 3.0 {
                            held.push((b.id, 0.0, 0.0));
                            throw_x = 0.0;
                            throw_y = 0.0;
                            sweep.pressed = false;
                            rolling = None;
                        } else if dx.abs() < 0.025 && !sweep.pressed && b.vx.abs() > 2.0 {
                            rolling = None;
                        } else {
                            drive(b, mx);
                        }
                    } else {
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
                            b.x = (mx + ox).clamp(b.r, sw - b.r);
                            b.y = (my + oy).clamp(b.r, floor - b.r);
                            b.vx = throw_x.clamp(-22.0, 22.0);
                            b.vy = throw_y.clamp(-22.0, 22.0);
                            b.on = AIR;
                            if held.len() == 1 && (b.x - old).abs() > 0.1 {
                                if let Some((i, _)) = snow {
                                    let s = &surf[i];
                                    if let Some(h) = heaps.get_mut(&s.key) {
                                        let top = s.y - depth(s, h, b.x);
                                        if b.y + b.r >= top - 1.0 && b.y < s.y + 1.0 {
                                            let dist = (b.x - old).abs();
                                            b.angle += (b.x - old) / b.r;
                                            collect_snow(b, s, h, dist);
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
                if set.tree {
                    tree.step(mx, my, floor, sw, weather.wind);
                    set.tree_x = tree.x / sw;
                }
                let want = if l || r {
                    solid
                } else {
                    over.is_some()
                        || over_tree
                        || contact.is_some_and(|(i, h)| my >= surf[i].y - h && my < surf[i].y)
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

                    if m.age < SINK && m.age % 12 == 0 && !m.parts.is_empty() {
                        let p = m.parts[(rng.f() * m.parts.len() as f32) as usize % m.parts.len()];
                        let k = ease(m.age as f32 / SINK as f32);
                        let side = if rng.f() < 0.5 { -1.0 } else { 1.0 };
                        puffs.push(Puff {
                            x: p.x + side * p.r * (1.0 - k * 0.5),
                            y: p.y + (m.high * 0.5) * k,
                            vx: side * (0.4 + rng.f()),
                            vy: -rng.f(),
                            life: 30,
                        });
                    }
                }
                for m in mounds.iter_mut() {
                    if m.age > SINK * 2 {
                        m.parts.clear();
                    }
                }

                puffs.truncate(600);
            }
            cv.clear();

            for f in &weather.flakes {
                let a = (0.19 + 0.33 * f.r + 0.09 * (f.p / std::f32::consts::TAU)) * ease(f.y / 95.0);
                cv.disc(f.x, f.y, f.r, 0xEEEEEF, a);
                if f.r > 1.0 {
                    cv.disc(
                        f.x + f.p.cos(),
                        f.y + f.p.sin() * 0.6,
                        f.r * 0.54,
                        0xD6D6D6,
                        a,
                    );
                }
            }
            for (i, s) in surf.iter().enumerate() {
                let Some(heap) = heaps.get(&s.key) else {
                    continue;
                };
                if s.y <= MAXH || still.contains_key(&s.key) {
                    continue;
                }
                cv.mark(s.l, s.y - MAXH, s.r, s.y);
                for x in s.l.max(0.0) as i32..s.r.min(sw) as i32 {
                    let v = depth(s, heap, x as f32);
                    if v < 0.15 || !visible(&surf, i, x as f32) {
                        continue;
                    }
                    let top = s.y - v;
                    for y in top.floor() as i32..s.y as i32 {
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
            let bodies: Vec<u32> = balls
                .iter()
                .filter(|b| b.level > 0 && !b.top)
                .map(|b| b.under)
                .collect();
            if set.tree {
                draw_tree(&mut cv, &tree, tick);
            }
            for m in &mounds {
                let base = surf.iter().find(|s| s.key == m.on).map_or(floor, |s| s.y);

                if m.age < SINK {
                    let k = ease(m.age as f32 / SINK as f32);
                    let head = m.parts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                    let root = m.parts.iter().map(|p| p.x).next().unwrap_or(m.x);
                    for p in &m.parts {
                        let r = p.r * (1.0 - 0.55 * k);
                        let sway =
                            (m.age as f32 * 0.11).sin() * 5.0 * (1.0 - k) * ((base - p.y) / 120.0);
                        let x = p.x + sway + (m.x - root) * k;
                        let y = p.y + (base - r * 0.4 - p.y) * k * k;
                        cv.disc(x, y, r, 0xC4CAD4, 1.0);
                        cv.disc(x - r * 0.08, y - r * 0.1, r * 0.88, 0xEDEFF2, 1.0);
                        if p.y == head && k < 0.7 {
                            art::face(&mut cv, &Ball { x, y, r, ..*p }, tick, weather.wind);
                        }
                    }
                }
                let rise = ease((m.age as f32 - 48.0) / (SINK as f32));
                let high = m.high * rise;
                if high < 1.0 {
                    continue;
                }
                let half = m.half * (0.6 + 0.4 * rise);
                cv.mark(m.x - half, base - high - 2.0, m.x + half, base);
                for x in (m.x - half) as i32..(m.x + half) as i32 {
                    let top = base - high * bell((x as f32 - m.x) / half);
                    for y in top as i32..base as i32 {
                        cv.blend(x, y, SNOW, y as f32 + 1.0 - top);
                    }
                }
            }
            for b in &balls {
                art::snowball(&mut cv, b);
                if bodies.contains(&b.id) {
                    art::twigs(&mut cv, b);
                }
                if b.level > 0 && !b.top {
                    art::face(&mut cv, b, tick, weather.wind);
                    if b.style >= 6 {
                        hat(&mut cv, b.x, b.y, b.r, (b.style - 6) % 5);
                    }
                }
            }
            for p in &puffs {
                cv.disc(
                    p.x,
                    p.y,
                    (0.75 + 1.45 * (p.x * 0.08).sin().abs()) * (p.life as f32 / 7.0).min(1.0),
                    0xF2F5FA,
                    (p.life as f32 / 8.0).min(0.95),
                );
            }

            for r in &menus {
                for y in r.t.max(0)..r.b.min(h) {
                    let (a, z) = (r.l.clamp(0, w), r.r.clamp(0, w));
                    cv.px[(y * w + a) as usize..(y * w + z) as usize].fill(0);
                }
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
            let busy = start < active_until || !puffs.is_empty()
                || balls.iter().any(|b| b.vx.abs() + b.vy.abs() > 0.15)
                || (set.tree && tree.speed.abs() + tree.vx.abs() + tree.vy.abs() > 0.12)
                || mounds.iter().any(|m| m.age < SINK * 2);
            let period = if busy { 16 } else { 33 };
            thread::sleep(Duration::from_millis(period).saturating_sub(start.elapsed()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let r = Rect {
            l: 0,
            t: 0,
            r: 1920,
            b: 1080,
        };
        assert!(is_fullscreen(r, 1920, 1080, false, "Game"));
        assert!(!is_fullscreen(r, 1920, 1080, true, "Chrome"));
        for c in ["WorkerW", "Progman", "#32769"] {
            assert!(!is_fullscreen(r, 1920, 1080, false, c));
        }
        assert!(!is_fullscreen(
            Rect { b: 1032, ..r },
            1920,
            1080,
            false,
            "App"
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
        for i in 0..=SINK {
            let k = ease(i as f32 / SINK as f32);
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
                    &[],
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
        assert_eq!(w.mounds[0].parts.len(), 4);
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
            if n == 240 { assert!(w.flakes.len() <= 2); }
            assert!(w.flakes.iter().all(|f| (0.0..1920.0).contains(&f.x)
                && f.vy > 0.0 && f.vy < 2.7 && f.vx.abs() < 2.0));
        }
        assert!((65..=120).contains(&w.flakes.len()));
        assert!(w.flakes.iter().any(|f| f.vx > 0.0));
        assert!(w.flakes.iter().any(|f| f.vx < 0.0));
    }
}
