use super::*;

#[link(name = "user32")]
extern "system" {
    pub fn FindWindowW(class: *const u16, name: *const u16) -> H;
    pub fn SetForegroundWindow(h: H) -> i32;
    fn WindowFromPoint(p: Pt) -> H;
    fn SendMessageW(h: H, m: u32, w: usize, l: isize) -> isize;
    fn CreateIconIndirect(i: *const IconInfo) -> H;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        h: i32,
        w: i32,
        e: i32,
        o: i32,
        weight: i32,
        i: u32,
        u: u32,
        s: u32,
        cs: u32,
        op: u32,
        cp: u32,
        q: u32,
        p: u32,
        face: *const u16,
    ) -> H;
    fn SetTextColor(dc: H, c: u32) -> u32;
    fn SetBkMode(dc: H, m: i32) -> i32;
    fn TextOutW(dc: H, x: i32, y: i32, s: *const u16, n: i32) -> i32;
    fn GetDeviceCaps(dc: H, i: i32) -> i32;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, data: *const c_void) -> H;
    fn GdiFlush() -> i32;
}
#[repr(C)]
struct IconInfo {
    icon: i32,
    x: u32,
    y: u32,
    mask: H,
    color: H,
}

const LOGO: &[u8] = include_bytes!("logo.bin");
const ORANGE: u32 = 0xF76414;
const WHITE: u32 = 0xF2F4F7;
const GREY: u32 = 0xC1CAD4;
const W: f32 = 446.0;
const HG: f32 = 688.0;

pub struct Settings {
    pub amount: f32,
    pub wind: f32,
    pub on_windows: bool,
    pub paused: bool,
    pub clear: bool,
    pub quit: bool,
    pub tree: bool,
    pub tree_x: f32,
    pub scale: f32,
    pub behind: bool,
}

pub struct Panel {
    pub win: H,
    cv: Canvas,
    text: Canvas,
    dc: H,
    tdc: H,
    k: f32,
    pos: Pt,
    was: bool,
    grab: u8,
    off: (i32, i32),
    last: u64,
    extra: (u32, u32, bool),
}

unsafe fn surface(w: i32, h: i32) -> (H, Canvas) {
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
        std::process::exit(1);
    }
    SelectObject(dc, bmp);
    (
        dc,
        Canvas {
            px: std::slice::from_raw_parts_mut(bits, (w * h) as usize),
            w,
            h,
            dirty: Vec::new(),
        },
    )
}

pub fn inside(x: f32, y: f32, l: f32, t: f32, w: f32, h: f32) -> bool {
    x >= l && x < l + w && y >= t && y < t + h
}
pub fn slide(x: f32) -> f32 {
    ((x - 24.0) / (W - 48.0)).clamp(0.0, 1.0)
}

impl Panel {
    pub unsafe fn new(sw: i32, sh: i32) -> Panel {
        let screen = CreateCompatibleDC(null_mut());
        let k = (GetDeviceCaps(screen, 88) as f32 / 96.0)
            .max(1.0)
            .min((sh as f32 - 60.0) / HG)
            .min(sw as f32 / W);
        let (w, h) = ((W * k) as i32, (HG * k) as i32);
        let (class, title) = (wide("STATIC"), wide("Snow Rust"));
        let pos = Pt {
            x: (sw - w) / 2,
            y: (sh - h) / 2,
        };

        let win = CreateWindowExW(
            0x80000 | 0x40000,
            class.as_ptr(),
            title.as_ptr(),
            0x80000000 | 0x20000 | 0x80000 | 0x100,
            pos.x,
            pos.y,
            w,
            h,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if win.is_null() {
            std::process::exit(1);
        }
        let (dc, cv) = surface(w, h);
        let (tdc, text) = surface(w, h);
        let color = surface(64, 64);
        for (p, c) in color.1.px.iter_mut().zip(LOGO.chunks_exact(4)) {
            *p = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        let bmi = Bmi {
            size: 40,
            w: 64,
            h: -64,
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
        let bmp = CreateDIBSection(color.0, &bmi, 0, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            std::ptr::copy_nonoverlapping(color.1.px.as_ptr(), bits, 64 * 64);
            let zero = [0u8; 512];
            let icon = CreateIconIndirect(&IconInfo {
                icon: 1,
                x: 0,
                y: 0,
                mask: CreateBitmap(64, 64, 1, 1, zero.as_ptr() as *const c_void),
                color: bmp,
            });
            SendMessageW(win, 0x80, 0, icon as isize);
            SendMessageW(win, 0x80, 1, icon as isize);
        }
        ShowWindow(win, 5);
        SetForegroundWindow(win);
        Panel {
            win,
            cv,
            text,
            dc,
            tdc,
            k,
            pos,
            was: false,
            grab: 0,
            off: (0, 0),
            last: 0,
            extra: (0, 0, false),
        }
    }

    fn rect(&mut self, l: f32, t: f32, w: f32, h: f32, radius: f32, rgb: u32) {
        let k = self.k;
        let (l, t, w, h, r) = (l * k, t * k, w * k, h * k, radius * k);
        for y in t as i32..(t + h).ceil() as i32 {
            for x in l as i32..(l + w).ceil() as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let dx = (l + r - px).max(px - (l + w - r)).max(0.0);
                let dy = (t + r - py).max(py - (t + h - r)).max(0.0);
                self.cv
                    .blend(x, y, rgb, (r - (dx * dx + dy * dy).sqrt() + 0.5).min(1.0));
            }
        }
    }

    unsafe fn label(&mut self, x: f32, y: f32, s: &str, size: f32, bold: bool, rgb: u32) {
        let face = wide("Segoe UI");
        let font = CreateFontW(
            -(size * self.k) as i32,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            face.as_ptr(),
        );
        let old = SelectObject(self.tdc, font);
        SetTextColor(self.tdc, 0xFFFFFF);
        SetBkMode(self.tdc, 1);
        let t: Vec<u16> = s.encode_utf16().collect();
        TextOutW(
            self.tdc,
            (x * self.k) as i32,
            (y * self.k) as i32,
            t.as_ptr(),
            t.len() as i32,
        );
        GdiFlush();
        SelectObject(self.tdc, old);
        DeleteObject(font);

        let (top, bottom) = ((y * self.k) as i32, ((y + size * 1.5) * self.k) as i32);
        for py in top.max(0)..bottom.min(self.text.h) {
            for px in 0..self.text.w {
                let i = (py * self.text.w + px) as usize;
                let a = (self.text.px[i] >> 16) & 255;
                if a != 0 {
                    self.cv.blend(px, py, rgb, a as f32 / 255.0);
                    self.text.px[i] = 0;
                }
            }
        }
    }

    unsafe fn draw(&mut self, set: &Settings, hover: (f32, f32)) {
        self.cv.px.fill(0);
        self.rect(0.0, 0.0, W, HG, 10.0, 0x2C2C2C);
        self.rect(1.0, 1.0, W - 2.0, HG - 2.0, 9.0, 0x121212);
        let side = (56.0 * self.k) as i32;
        let (ox, oy) = ((18.0 * self.k) as i32, (16.0 * self.k) as i32);
        for y in 0..side {
            for x in 0..side {
                let i = ((y * 64 / side) * 64 + x * 64 / side) as usize * 4;
                let a = LOGO[i + 3] as f32 / 255.0;
                if a > 0.0 {
                    let c = |v: u8| (v as f32 / a).min(255.0) as u32;
                    self.cv.blend(
                        ox + x,
                        oy + y,
                        c(LOGO[i + 2]) << 16 | c(LOGO[i + 1]) << 8 | c(LOGO[i]),
                        a,
                    );
                }
            }
        }

        self.label(86.0, 17.0, "SnowRust", 25.0, true, WHITE);
        self.label(
            87.0,
            51.0,
            if set.paused { "Paused" } else { "Snowing" },
            16.0,
            false,
            ORANGE,
        );
        self.label(W - 66.0, 14.0, "-", 21.0, false, WHITE);
        self.label(W - 33.0, 13.0, "x", 22.0, false, WHITE);
        self.rect(20.0, 84.0, W - 40.0, 1.0, 0.0, 0x41464A);
        for (y, eng, v) in [
            (96.0, "Snowfall", set.amount),
            (148.0, "Wind", set.wind),
            (280.0, "Tree height", (set.scale - 0.65) / 1.55),
            (332.0, "Horizontal position", set.tree_x),
        ] {
            self.label(24.0, y, eng, 17.0, false, WHITE);
            let val = if y == 280.0 {
                format!("{:.0} px", set.scale * TREE_H)
            } else {
                format!("{:.0}%", 100.0 * v)
            };
            self.label(W - 82.0, y, &val, 16.0, true, WHITE);
            self.rect(24.0, y + 31.0, W - 48.0, 5.0, 2.0, 0x394148);
            self.rect(24.0, y + 31.0, (W - 48.0) * v, 5.0, 2.0, ORANGE);
            self.rect(16.0 + (W - 48.0) * v, y + 25.0, 16.0, 16.0, 8.0, WHITE);
        }
        for (y, eng, on) in [
            (207.0, "Snow on windows", set.on_windows),
            (243.0, "Show tree", set.tree),
            (388.0, "Keep tree behind windows", set.behind),
        ] {
            self.label(24.0, y, eng, 17.0, false, WHITE);
            self.rect(
                W - 68.0,
                y,
                44.0,
                23.0,
                11.0,
                if on { ORANGE } else { 0x475058 },
            );
            self.rect(
                if on { W - 45.0 } else { W - 66.0 },
                y + 2.0,
                19.0,
                19.0,
                9.0,
                WHITE,
            );
        }
        let hot = |x| inside(hover.0, hover.1, x, 429.0, 193.0, 42.0);
        self.rect(
            24.0,
            429.0,
            193.0,
            42.0,
            9.0,
            if hot(24.0) { 0xFF913B } else { ORANGE },
        );
        self.label(
            65.0,
            439.0,
            if set.paused { "Resume" } else { "Pause" },
            17.0,
            true,
            0x111111,
        );
        self.rect(
            229.0,
            429.0,
            193.0,
            42.0,
            9.0,
            if hot(229.0) { 0x414953 } else { 0x282D32 },
        );
        self.label(245.0, 439.0, "Clear snowmen", 16.0, true, WHITE);
        self.label(24.0, 488.0, "Build a snowman", 19.0, true, 0xFF995F);
        for (i, eng) in [
            "Sweep along a snowy edge to roll one ball.",
            "Move off the edge before starting the next.",
            "Gently release one ball above another.",
            "Lift the head or drag the body to move both.",
            "Roll a ball into a snowman to knock it down.",
            "Ctrl + Alt + S   Pause       Ctrl + Alt + Q   Quit",
        ]
        .iter()
        .enumerate()
        {
            self.label(
                24.0,
                520.0 + i as f32 * 24.0,
                eng,
                16.0,
                false,
                if i == 5 { GREY } else { WHITE },
            );
        }
        let size = Pt {
            x: self.cv.w,
            y: self.cv.h,
        };
        let zero = Pt { x: 0, y: 0 };
        let blend = Blend {
            op: 0,
            flags: 0,
            alpha: 255,
            format: 1,
        };
        UpdateLayeredWindow(
            self.win,
            null_mut(),
            &self.pos,
            &size,
            self.dc,
            &zero,
            0,
            &blend,
            2,
        );
    }

    pub unsafe fn is_exposed(&self) -> bool {
        IsIconic(self.win) == 0
            && (GetForegroundWindow() == self.win
                || WindowFromPoint(Pt {
                    x: self.pos.x + self.cv.w / 2,
                    y: self.pos.y + self.cv.h / 2,
                }) == self.win)
    }
    pub unsafe fn update(&mut self, set: &mut Settings) -> bool {
        if IsWindow(self.win) == 0 {
            return false;
        }
        if IsIconic(self.win) != 0 {
            self.last = 0;
            return true;
        }
        let mut m = Pt { x: 0, y: 0 };
        GetCursorPos(&mut m);
        let over = WindowFromPoint(Pt { x: m.x, y: m.y }) == self.win;
        let down = GetAsyncKeyState(1) < 0;
        let (x, y) = (
            (m.x - self.pos.x) as f32 / self.k,
            (m.y - self.pos.y) as f32 / self.k,
        );
        if down && !self.was && over {
            if inside(x, y, W - 36.0, 6.0, 30.0, 30.0) {
                set.quit = true;
            } else if inside(x, y, W - 70.0, 6.0, 30.0, 30.0) {
                ShowWindow(self.win, 6);
            } else if inside(x, y, 16.0, 118.0, W - 32.0, 26.0) {
                self.grab = 2;
            } else if inside(x, y, 16.0, 170.0, W - 32.0, 26.0) {
                self.grab = 3;
            } else if (203.0..236.0).contains(&y) {
                set.on_windows = !set.on_windows;
            } else if (239.0..272.0).contains(&y) {
                set.tree = !set.tree;
            } else if inside(x, y, 16.0, 302.0, W - 32.0, 26.0) {
                self.grab = 4;
            } else if inside(x, y, 16.0, 354.0, W - 32.0, 26.0) {
                self.grab = 5;
            } else if (383.0..416.0).contains(&y) {
                set.behind = !set.behind;
            } else if inside(x, y, 24.0, 429.0, 193.0, 42.0) {
                set.paused = !set.paused;
            } else if inside(x, y, 229.0, 429.0, 193.0, 42.0) {
                set.clear = true;
            } else if y < 90.0 {
                self.grab = 1;
                self.off = (m.x - self.pos.x, m.y - self.pos.y);
            }
        }
        if !down {
            self.grab = 0;
        }
        self.was = down;
        match self.grab {
            1 => {
                self.pos = Pt {
                    x: (m.x - self.off.0).clamp(0, (GetSystemMetrics(0) - self.cv.w).max(0)),
                    y: (m.y - self.off.1).clamp(0, (GetSystemMetrics(1) - self.cv.h).max(0)),
                }
            }
            2 => set.amount = slide(x),
            3 => set.wind = slide(x),
            4 => set.scale = 0.65 + 1.55 * slide(x),
            5 => set.tree_x = slide(x),
            _ => {}
        }

        let hover = if over && y > 429.0 && y < 471.0 {
            if x < 222.0 {
                1
            } else {
                2
            }
        } else {
            0
        };
        let state = 1
            + (set.amount * 1000.0) as u64
            + (set.wind * 1000.0) as u64 * 1001
            + (set.on_windows as u64) * 3_000_000
            + (set.paused as u64) * 7_000_000
            + (set.tree as u64) * 44_000_000
            + hover * 11_000_000
            + (self.pos.x + 9999) as u64 * 100_000_000
            + (self.pos.y + 9999) as u64 * 10_000_000_000_000;
        let ext = (
            (set.tree_x * 1000.0) as u32,
            (set.scale * 1000.0) as u32,
            set.behind,
        );
        if state != self.last || ext != self.extra {
            self.extra = ext;
            self.last = state;
            self.draw(set, if hover > 0 { (x, y) } else { (-1.0, -1.0) });
        }
        true
    }
}
#[cfg(test)]
#[test]
#[ignore = "requires a visible Windows desktop"]
fn interactive_targets_do_not_take_focus() {
    unsafe {
        SetProcessDPIAware();
        let mut targets = Targets::new(GetSystemMetrics(0), GetSystemMetrics(1));
        assert!(!targets.hwnd.is_null());
        let old = GetForegroundWindow();
        let ball = Ball {
            x: 135.0,
            y: 161.0,
            r: 17.0,
            id: 1,
            ..Default::default()
        };
        targets.update(&[ball], &Rect::default(), &[]);
        assert!(targets.shown);
        assert_ne!(GetWindowLongW(targets.hwnd, -20) & 0x08000000, 0);
        assert_eq!(old, GetForegroundWindow());
        assert_eq!(WindowFromPoint(Pt { x: 135, y: 161 }), targets.hwnd);
        assert_ne!(WindowFromPoint(Pt { x: 170, y: 161 }), targets.hwnd);
        targets.update(
            &[ball],
            &Rect {
                l: 110,
                t: 105,
                r: 180,
                b: 200,
            },
            &[],
        );
        assert_ne!(WindowFromPoint(Pt { x: 135, y: 161 }), targets.hwnd);
        targets.hide();
        assert_eq!(old, GetForegroundWindow());
    }
}
