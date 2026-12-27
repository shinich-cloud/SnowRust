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
const GREY: u32 = 0x8C8C8C;
const W: f32 = 340.0;
const HG: f32 = 516.0;

pub struct Settings {
    pub amount: f32,
    pub wind: f32,
    pub on_windows: bool,
    pub paused: bool,
    pub clear: bool,
    pub quit: bool,
    pub tree: bool,
    pub tree_x: f32,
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
        let k = (GetDeviceCaps(screen, 88) as f32 / 96.0).max(1.0);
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
        self.label(86.0, 22.0, "Snow Rust", 24.0, true, WHITE);
        self.label(
            87.0,
            53.0,
            if set.paused { "paused" } else { "snowing" },
            12.0,
            false,
            ORANGE,
        );
        self.label(W - 62.0, 10.0, "-", 16.0, false, GREY);
        self.label(W - 28.0, 9.0, "x", 20.0, false, GREY);
        self.rect(18.0, 88.0, W - 36.0, 2.0, 1.0, ORANGE);

        for (y, name, v) in [
            (106.0, "Snow amount", set.amount),
            (164.0, "Wind", set.wind),
        ] {
            self.label(24.0, y, name, 14.0, false, WHITE);
            let pct = format!("{}%", (v * 100.0).round());
            self.label(W - 62.0, y, &pct, 14.0, false, GREY);
            self.rect(24.0, y + 30.0, W - 48.0, 4.0, 2.0, 0x2C2C2C);
            self.rect(24.0, y + 30.0, (W - 48.0) * v, 4.0, 2.0, ORANGE);
            self.rect(17.0 + (W - 48.0) * v, y + 25.0, 14.0, 14.0, 7.0, WHITE);
        }
        self.label(24.0, 224.0, "Snow on windows", 14.0, false, WHITE);
        self.rect(
            W - 68.0,
            223.0,
            44.0,
            22.0,
            11.0,
            if set.on_windows { ORANGE } else { 0x2C2C2C },
        );
        self.rect(
            if set.on_windows { W - 44.0 } else { W - 66.0 },
            225.0,
            18.0,
            18.0,
            9.0,
            WHITE,
        );

        self.label(24.0, 258.0, "Christmas tree", 14.0, false, WHITE);
        self.rect(
            W - 68.0,
            257.0,
            44.0,
            22.0,
            11.0,
            if set.tree { ORANGE } else { 0x2C2C2C },
        );
        self.rect(
            if set.tree { W - 44.0 } else { W - 66.0 },
            259.0,
            18.0,
            18.0,
            9.0,
            WHITE,
        );

        let hot = |t: f32| inside(hover.0, hover.1, 24.0, t, W - 48.0, 36.0);
        self.rect(
            24.0,
            296.0,
            W - 48.0,
            36.0,
            6.0,
            if hot(296.0) { 0xFF7A2E } else { ORANGE },
        );
        self.label(
            140.0,
            304.0,
            if set.paused { "Resume" } else { " Pause" },
            14.0,
            true,
            0x121212,
        );
        self.rect(
            24.0,
            342.0,
            W - 48.0,
            36.0,
            6.0,
            if hot(342.0) { 0x2C2C2C } else { 0x1D1D1D },
        );
        self.label(108.0, 350.0, "Remove snowmen", 14.0, false, WHITE);
        for (i, line) in [
            "Sweep across fresh snow to roll a ball",
            "Drop one ball gently onto another",
            "Drag to move, Shift + drag to take apart",
            "Right-click a head to change outfit",
            "Ctrl+Alt+S pause, Ctrl+Alt+Q quit",
        ]
        .iter()
        .enumerate()
        {
            self.label(24.0, 396.0 + i as f32 * 21.0, line, 12.0, false, GREY);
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
            } else if inside(x, y, 16.0, 124.0, W - 32.0, 26.0) {
                self.grab = 2;
            } else if inside(x, y, 16.0, 182.0, W - 32.0, 26.0) {
                self.grab = 3;
            } else if inside(x, y, W - 72.0, 218.0, 52.0, 32.0) {
                set.on_windows = !set.on_windows;
            } else if inside(x, y, W - 72.0, 252.0, 52.0, 32.0) {
                set.tree = !set.tree;
            } else if inside(x, y, 24.0, 296.0, W - 48.0, 36.0) {
                set.paused = !set.paused;
            } else if inside(x, y, 24.0, 342.0, W - 48.0, 36.0) {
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
            _ => {}
        }

        let hover = if over && y > 294.0 && y < 380.0 {
            if y < 338.0 {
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
        if state != self.last {
            self.last = state;
            self.draw(set, if hover > 0 { (x, y) } else { (-1.0, -1.0) });
        }
        true
    }
}
