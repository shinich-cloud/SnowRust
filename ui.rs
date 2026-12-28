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
    fn GetTextExtentPoint32W(dc: H, s: *const u16, n: i32, size: *mut Pt) -> i32;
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

const AA: i32 = 4;
const LOGO: &[u8] = include_bytes!("logo.bin");
const ORANGE: u32 = 0xFF803E;
const WHITE: u32 = 0xF2F4F7;
const GREY: u32 = 0xB6C2D2;
const W: f32 = 448.0;
const HG: f32 = 672.0;

pub struct Settings {
    pub amount: f32,
    pub wind: f32,
    pub on_windows: bool,
    pub paused: bool,
    pub clear: bool,
    pub quit: bool,
    pub tree: bool,

    pub scale: f32,
    pub behind: bool,
}

struct LabelMask {
    text: String,
    size: i32,
    bold: bool,
    width: i32,
    height: i32,
    pixels: Vec<(i32, i32, u8)>,
}
type PanelState = ([u32; 3], [bool; 4], Hit, i32, i32, u8);

pub struct Panel {
    labels: HashMap<(u32, u32), LabelMask>,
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
    last: Option<PanelState>,
}

pub(super) unsafe fn replace_surface(dc: &mut H, canvas: &mut Canvas, w: i32, h: i32) {
    let old_dc = *dc;
    let old_bitmap = GetCurrentObject(old_dc, 7); // OBJ_BITMAP
    (*dc, *canvas) = surface(w, h);
    DeleteDC(old_dc);
    DeleteObject(old_bitmap);
}

pub(super) unsafe fn surface(w: i32, h: i32) -> (H, Canvas) {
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
const EDGE: f32 = 40.;
const SLIDERS: [(f32, &str); 3] = [(124., "Snowfall"), (186., "Wind"), (354., "Tree height")];
const SWITCHES: [(f32, &str); 3] = [
    (232., "Snow on windows"),
    (292., "Show tree"),
    (389., "Keep tree behind windows"),
];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    None,
    Title,
    Minimize,
    Close,
    Track(usize),
    Switch(usize),
    Pause,
    Clear,
}
const BUTTONS: [(Hit, f32, f32, f32, f32); 4] = [
    (Hit::Minimize, 356., 16., 36., 36.),
    (Hit::Close, 396., 16., 36., 36.),
    (Hit::Pause, 20., 434., 198., 46.),
    (Hit::Clear, 230., 434., 198., 46.),
];
fn target(x: f32, y: f32) -> Hit {
    for (hit, l, t, w, h) in BUTTONS {
        if inside(x, y, l, t, w, h) {
            return hit;
        }
    }
    for (i, (cy, _)) in SLIDERS.iter().enumerate() {
        if inside(x, y, EDGE - 12., cy - 15., W - 2. * EDGE + 24., 30.) {
            return Hit::Track(i);
        }
    }
    for (i, (cy, _)) in SWITCHES.iter().enumerate() {
        if inside(x, y, 24., cy - 18., W - 48., 36.) {
            return Hit::Switch(i);
        }
    }
    if y < 68. {
        Hit::Title
    } else {
        Hit::None
    }
}
fn slide(x: f32) -> f32 {
    ((x - EDGE) / (W - 2. * EDGE)).clamp(0., 1.)
}

impl Panel {
    unsafe fn scale(sw: i32, sh: i32) -> f32 {
        let screen = CreateCompatibleDC(null_mut());
        let dpi = GetDeviceCaps(screen, 88);
        DeleteDC(screen);
        // Keep controls accessible on small screens, even with a large system DPI.
        (dpi as f32 / 96.)
            .max(1.)
            .min((sh - 60).max(1) as f32 / HG)
            .min(sw as f32 / W)
    }

    pub unsafe fn resize(&mut self, sw: i32, sh: i32) {
        let k = Self::scale(sw, sh);
        let (w, h) = ((W * k) as i32, (HG * k) as i32);
        if self.k != k {
            replace_surface(&mut self.dc, &mut self.cv, w, h);
            replace_surface(
                &mut self.tdc,
                &mut self.text,
                w * AA,
                (48. * k).ceil() as i32 * AA,
            );
            self.k = k;
            self.labels.clear();
        }
        self.pos.x = self.pos.x.clamp(0, (sw - w).max(0));
        self.pos.y = self.pos.y.clamp(0, (sh - h).max(0));
        self.grab = 0;
        self.last = None;
    }

    pub unsafe fn new(sw: i32, sh: i32) -> Panel {
        let k = Self::scale(sw, sh);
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
        let (tdc, text) = surface(w * AA, (48. * k).ceil() as i32 * AA);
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
            labels: HashMap::new(),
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
            last: None,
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

    #[allow(clippy::too_many_arguments)] // Text layout and paint parameters
    unsafe fn label(
        &mut self,
        x: f32,
        y: f32,
        align: f32,
        s: &str,
        size: f32,
        bold: bool,
        rgb: u32,
    ) {
        // Each label has a stable anchor, including changing slider values.
        let key = (x.to_bits(), y.to_bits());
        let pixels = (size * self.k).round() as i32;
        if !self
            .labels
            .get(&key)
            .is_some_and(|m| m.text == s && m.size == pixels && m.bold == bold)
        {
            let face = wide(if bold {
                "Segoe UI Semibold"
            } else {
                "Segoe UI"
            });
            let font = CreateFontW(
                -pixels * AA,
                0,
                0,
                0,
                if bold { 600 } else { 400 },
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
            let mut extent = Pt { x: 0, y: 0 };
            GetTextExtentPoint32W(self.tdc, t.as_ptr(), t.len() as i32, &mut extent);
            // Render only one line into a reusable coverage mask. Snap the origin
            // to physical pixels and average coverage before blending once.
            let width = (extent.x + AA - 1) / AA;
            let height = (extent.y + AA - 1) / AA;
            let mut mask = LabelMask {
                text: s.to_owned(),
                size: pixels,
                bold,
                width,
                height,
                pixels: Vec::new(),
            };
            TextOutW(self.tdc, 2 * AA, 0, t.as_ptr(), t.len() as i32);
            GdiFlush();
            SelectObject(self.tdc, old);
            DeleteObject(font);
            let stride = self.text.w as usize;
            for dy in 0..height.min(self.text.h / AA) {
                for dx in 0..(width + 4).min(self.text.w / AA) {
                    let start = (dy * self.text.w + dx) as usize * AA as usize;
                    let mut total = 0;
                    for line in 0..AA as usize {
                        let offset = start + line * stride;
                        for pixel in &mut self.text.px[offset..offset + AA as usize] {
                            total += *pixel & 255;
                            *pixel = 0;
                        }
                    }
                    if total > 0 {
                        let a = total as f32 / (255 * AA * AA) as f32;
                        mask.pixels.push((
                            dx - 2,
                            dy,
                            ((a * 1.24 - 0.09).clamp(0., 1.) * 255.).round() as u8,
                        ));
                    }
                }
            }
            self.labels.insert(key, mask);
        }
        let mask = &self.labels[&key];
        let left = (x * self.k - align * mask.width as f32).round() as i32;
        let top = (y * self.k - mask.height as f32 * 0.5).round() as i32;
        debug_assert!(
            left >= 0
                && top >= 0
                && left + mask.width <= self.cv.w
                && top + mask.height <= self.cv.h,
            "{s}"
        );
        for &(dx, dy, a) in &mask.pixels {
            self.cv.blend(left + dx, top + dy, rgb, a as f32 / 255.);
        }
    }
    unsafe fn sliders(&mut self, set: &Settings, hover: Hit, only: Option<usize>) {
        for (i, ((y, name), value)) in SLIDERS
            .into_iter()
            .zip([set.amount, set.wind, (set.scale - 0.65) / 1.55])
            .enumerate()
        {
            if only.is_some_and(|j| i != j) {
                continue;
            }
            let v = value.clamp(0., 1.);
            let val = if i == 2 {
                format!("{:.0} px", set.scale * TREE_H)
            } else {
                format!("{:.0}%", 100. * v)
            };
            self.label(EDGE, y - 28., 0., name, 16., false, WHITE);
            self.label(W - EDGE, y - 28., 1., &val, 15., true, 0xFFAA78);
            let width = W - 2. * EDGE;
            let x = EDGE + width * v;
            self.rect(EDGE, y - 2.5, width, 5., 2.5, 0x424C5C);
            if v > 0. {
                self.rect(EDGE, y - 2.5, width * v, 5., 2.5, ORANGE);
            }
            let r = if hover == Hit::Track(i) || self.grab == i as u8 + 2 {
                10.
            } else {
                8.
            };
            self.rect(x - r, y - r, 2. * r, 2. * r, r, WHITE);
        }
    }
    unsafe fn draw(&mut self, set: &Settings, hover: Hit) {
        let values = [
            set.amount.to_bits(),
            set.wind.to_bits(),
            set.scale.to_bits(),
        ];
        let flags = [set.on_windows, set.paused, set.tree, set.behind];
        let state = (values, flags, hover, self.pos.x, self.pos.y, self.grab);
        if self.last == Some(state) {
            return;
        }
        let old = self.last.replace(state);
        if let Some((prev, buttons, old_hover, _, _, grab)) = old {
            if buttons == flags && old_hover == hover && grab == self.grab {
                // The rest of the panel remains in its DIB, even when moving the window.
                for (i, (y, _)) in SLIDERS.iter().copied().enumerate() {
                    if prev[i] == values[i] {
                        continue;
                    }
                    let stride = self.cv.w as usize;
                    let x0 = (27. * self.k).round() as usize;
                    let x1 = stride - x0;
                    let y0 = ((y - 43.) * self.k).round() as usize;
                    let y1 = ((y + 12.) * self.k).round() as usize;
                    for row in y0..y1 {
                        self.cv.px[row * stride + x0..row * stride + x1].fill(0xff1c222c);
                    }
                    self.sliders(set, hover, Some(i));
                }
                self.present();
                return;
            }
        }
        self.cv.px.fill(0);
        self.rect(0.0, 0.0, W, HG, 17.0, 0x404853);
        self.rect(1.0, 1.0, W - 2.0, HG - 2.0, 16.0, 0x10141B);
        let side = (42.0 * self.k) as i32;
        let (ox, oy) = ((18.0 * self.k) as i32, (13.0 * self.k) as i32);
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

        self.label(70., 34., 0., "SnowRust", 23., true, WHITE);
        let (status, ink, bg) = if set.paused {
            ("Paused", 0xFFC397, 0x392920)
        } else {
            ("Snowing", 0x8DE8C5, 0x17332F)
        };
        self.rect(198., 21., 94., 26., 13., bg);
        self.rect(210., 31., 6., 6., 3., ink);
        self.label(250., 34., 0.5, status, 13., true, ink);
        for (y, h) in [(68., 190.), (268., 150.)] {
            self.rect(20., y, W - 40., h, 14., 0x1C222C);
        }
        for y in [210., 369.] {
            self.rect(EDGE, y, W - EDGE * 2., 1., 0., 0x333B48);
        }
        self.sliders(set, hover, None);
        for (i, ((y, name), on)) in SWITCHES
            .into_iter()
            .zip([set.on_windows, set.tree, set.behind])
            .enumerate()
        {
            let hot = hover == Hit::Switch(i);
            self.label(EDGE, y, 0., name, 16., false, WHITE);
            self.rect(
                W - EDGE - 42.,
                y - 11.,
                42.,
                22.,
                11.,
                match (on, hot) {
                    (true, true) => 0xFF995F,
                    (true, false) => ORANGE,
                    (false, true) => 0x637184,
                    _ => 0x475262,
                },
            );
            self.rect(
                W - EDGE - if on { 19. } else { 39. },
                y - 8.,
                16.,
                16.,
                8.,
                WHITE,
            );
        }
        for (id, l, t, w, h) in BUTTONS {
            let hot = hover == id;
            let (x, y) = (l + w / 2., t + h / 2.);
            if matches!(id, Hit::Close | Hit::Minimize) {
                if hot {
                    self.rect(
                        l,
                        t,
                        w,
                        h,
                        8.,
                        if id == Hit::Close { 0xBE404B } else { 0x303945 },
                    );
                }
                if id == Hit::Minimize {
                    self.rect(x - 6., y - 1., 12., 2., 1., WHITE);
                } else {
                    let k = self.k;
                    for d in [-5., 5.] {
                        self.cv.line(
                            (x - 5.) * k,
                            (y - d) * k,
                            (x + 5.) * k,
                            (y + d) * k,
                            k,
                            k,
                            WHITE,
                        );
                    }
                }
            } else {
                let primary = id == Hit::Pause;
                let (txt, color, fill) = if primary {
                    (
                        if set.paused { "Resume" } else { "Pause" },
                        0x17120F,
                        if hot { 0xFF9A61 } else { ORANGE },
                    )
                } else {
                    (
                        "Clear snowmen",
                        WHITE,
                        if hot { 0x3A4555 } else { 0x28313E },
                    )
                };
                self.rect(l, t, w, h, 11., fill);
                self.label(x, y, 0.5, txt, 16., true, color);
            }
        }
        self.label(24., 510., 0., "Build a snowman", 17., true, WHITE);
        for (i, (num, line)) in [
            ("1", "Sweep along a snowy edge to roll a ball."),
            ("2", "Move off the edge, then roll a second ball."),
            ("3", "Drop one onto the other. Drag the body to move."),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 539. + 26. * i as f32;
            self.rect(24., y - 9., 18., 18., 6., 0x34271F);
            self.label(33., y, 0.5, num, 12., true, 0xFFAE80);
            self.label(52., y, 0., line, 15., false, GREY);
        }
        self.rect(24., 615., 400., 1., 0., 0x303844);
        for (x, key, action) in [
            (
                24.,
                "Ctrl + Alt + S",
                if set.paused { "Resume" } else { "Pause" },
            ),
            (293., "Ctrl + Alt + Q", "Quit"),
        ] {
            self.rect(x, 631., 96., 25., 6., 0x222B37);
            self.label(x + 48., 643.5, 0.5, key, 13., false, WHITE);
            self.label(x + 106., 643.5, 0., action, 14., false, GREY);
        }
        self.present();
    }

    unsafe fn present(&self) {
        if self.win.is_null() {
            return;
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

    // Keep both edges of clicks that begin and end between animation frames.
    pub unsafe fn button(&mut self, set: &mut Settings, point: &Pt, down: bool) {
        if IsIconic(self.win) == 0 {
            self.sample(set, point, true, down);
        }
    }

    pub unsafe fn update(&mut self, set: &mut Settings) -> bool {
        if IsWindow(self.win) == 0 {
            return false;
        }
        if IsIconic(self.win) != 0 {
            self.last = None;
            self.grab = 0;
            self.was = false;
            return true;
        }
        let mut m = Pt { x: 0, y: 0 };
        GetCursorPos(&mut m);
        let over = WindowFromPoint(Pt { x: m.x, y: m.y }) == self.win;
        let hover = self.sample(set, &m, over, GetAsyncKeyState(1) < 0);
        self.draw(set, hover);
        true
    }

    unsafe fn sample(&mut self, set: &mut Settings, m: &Pt, over: bool, down: bool) -> Hit {
        let (x, y) = (
            (m.x - self.pos.x) as f32 / self.k,
            (m.y - self.pos.y) as f32 / self.k,
        );
        let hover = if over { target(x, y) } else { Hit::None };
        if down && !self.was {
            match hover {
                Hit::Close => set.quit = true,
                Hit::Minimize => {
                    ShowWindow(self.win, 6);
                }
                Hit::Track(i) => self.grab = i as u8 + 2,
                Hit::Switch(0) => set.on_windows = !set.on_windows,
                Hit::Switch(1) => set.tree = !set.tree,
                Hit::Switch(2) => set.behind = !set.behind,
                Hit::Pause => set.paused = !set.paused,
                Hit::Clear => set.clear = true,
                Hit::Title => {
                    self.grab = 1;
                    self.off = (m.x - self.pos.x, m.y - self.pos.y);
                }
                _ => {}
            }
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

            _ => {}
        }

        if !down {
            self.grab = 0;
        }
        match self.grab {
            2..=4 => Hit::Track(self.grab as usize - 2),
            1 => Hit::Title,
            _ => hover,
        }
    }

    pub fn moving(&self) -> bool {
        self.grab == 1
    }
    pub fn dragging(&self) -> bool {
        self.grab != 0
    }
    // Keep pointer feedback independent of the slower desktop animation.
    pub unsafe fn wait(&mut self, set: &mut Settings, start: Instant, period: u64) {
        let budget = Duration::from_millis(period);
        let mut sampled = start;
        loop {
            let remaining = budget.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return;
            }
            let wait = if self.dragging() {
                Duration::from_millis(6)
                    .saturating_sub(sampled.elapsed())
                    .min(remaining)
            } else {
                remaining
            };
            // Return to the message pump on mouse presses, releases or keyboard input.
            if !wait.is_zero()
                && MsgWaitForMultipleObjectsEx(0, null(), wait.as_millis().max(1) as u32, 0x008D, 0)
                    != 258
            {
                return;
            }
            if !self.dragging() || start.elapsed() >= budget {
                return;
            }
            sampled = Instant::now();
            if !self.update(set) {
                set.quit = true;
                return;
            }
            if !self.dragging() || set.quit {
                return;
            }
        }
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
        targets.update(&[ball], &[]);
        assert!(targets.shown);
        assert_ne!(GetWindowLongW(targets.hwnd, -20) & 0x08000000, 0);
        assert_eq!(old, GetForegroundWindow());
        assert_eq!(WindowFromPoint(Pt { x: 135, y: 161 }), targets.hwnd);
        assert_ne!(WindowFromPoint(Pt { x: 170, y: 161 }), targets.hwnd);
        targets.update(
            &[ball],
            &[Rect {
                l: 110,
                t: 105,
                r: 180,
                b: 200,
            }],
        );
        assert_ne!(WindowFromPoint(Pt { x: 135, y: 161 }), targets.hwnd);
        targets.hide();
        assert_eq!(old, GetForegroundWindow());
    }
}

#[cfg(test)]
#[test]
fn panel_targets_match_rendered_controls() {
    for (id, x, y, w, h) in BUTTONS {
        assert_eq!(target(x + w / 2., y + h / 2.), id);
    }
    for (i, (y, _)) in SLIDERS.into_iter().enumerate() {
        for v in [0., 0.5, 1.] {
            let x = EDGE + v * (W - 2. * EDGE);
            assert_eq!(target(x, y), Hit::Track(i));
            assert_eq!(slide(x), v);
        }
    }
    for (i, (y, _)) in SWITCHES.into_iter().enumerate() {
        assert_eq!(target(W - EDGE - 10., y), Hit::Switch(i));
    }
    assert_eq!(target(W / 2., 456.), Hit::None);
}
#[cfg(test)]
#[test]
#[ignore = "render panel previews"]
fn render_panel() {
    std::fs::create_dir_all("target").unwrap();
    unsafe {
        for (index, k) in [1., 1.25, 1.5, 2.].into_iter().enumerate() {
            let (w, h) = ((W * k) as i32, (HG * k) as i32);
            let (dc, cv) = surface(w, h);
            let (tdc, text) = surface(w * AA, (48. * k).ceil() as i32 * AA);
            let mut p = Panel {
                labels: HashMap::new(),
                win: null_mut(),
                cv,
                text,
                dc,
                tdc,
                k,
                pos: Pt { x: 0, y: 0 },
                was: false,
                grab: 0,
                off: (0, 0),
                last: None,
            };
            let mut set = Settings {
                amount: match index {
                    1 => 1.,
                    3 => 0.91,
                    _ => 0.4,
                },
                wind: if index == 1 { 0. } else { 0.25 },
                on_windows: index != 1,
                paused: index == 1,
                clear: false,
                quit: false,
                tree: true,
                scale: if index == 1 || index == 3 { 2.2 } else { 1.35 },
                behind: true,
            };
            p.draw(&set, Hit::None);
            for i in 0..3 {
                p.grab = i as u8 + 2;
                let saved = (set.amount, set.wind, set.scale);
                for v in [0., 0.01, 0.55, 1., 0.97, 0.] {
                    match i {
                        0 => set.amount = v,
                        1 => set.wind = v,
                        _ => set.scale = 0.65 + v * 1.55,
                    }
                    p.draw(&set, Hit::Track(i));
                    let fast = p.cv.px.to_vec();
                    p.last = None;
                    p.draw(&set, Hit::Track(i));
                    assert!(fast == p.cv.px, "mismatch scale={k} slider={i} value={v}");
                }
                (set.amount, set.wind, set.scale) = saved;
            }
            p.grab = 0;
            p.draw(&set, Hit::None);
            let first = p.cv.px.to_vec();
            let entries = p.labels.len();
            let saved = set.amount;
            for v in [0., 0.09, 0.99, 1.] {
                set.amount = v;
                p.draw(&set, Hit::Track(0));
                let start = (140. * k) as usize * w as usize;
                assert_eq!(&first[start..], &p.cv.px[start..]);
            }
            set.amount = saved;
            p.draw(&set, Hit::None);
            assert_eq!(entries, p.labels.len());
            assert!(first == p.cv.px);
            std::fs::write(
                format!("target/ui{index}.raw"),
                std::slice::from_raw_parts(p.cv.px.as_ptr() as *const u8, (w * h * 4) as usize),
            )
            .unwrap();
        }
    }
}
#[cfg(test)]
unsafe fn test_panel() -> (Panel, Settings) {
    let (dc, cv) = surface(448, 672);
    let (tdc, text) = surface(448 * AA, 48 * AA);
    let p = Panel {
        win: null_mut(),
        cv,
        text,
        labels: HashMap::new(),
        dc,
        tdc,
        k: 1.,
        pos: Pt { x: 0, y: 0 },
        was: false,
        grab: 0,
        off: (0, 0),
        last: None,
    };
    let set = Settings {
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
    (p, set)
}

#[cfg(test)]
#[test]
fn clicks_between_frames_and_slider_release() {
    unsafe {
        let (mut p, mut set) = test_panel();
        let pause = Pt { x: 110, y: 456 };
        for expected in [true, false] {
            p.sample(&mut set, &pause, true, true);
            p.sample(&mut set, &pause, true, true);
            p.sample(&mut set, &pause, true, false);
            assert_eq!(set.paused, expected);
        }
        for (i, (y, _)) in SLIDERS.into_iter().enumerate() {
            let y = y as i32;
            p.sample(&mut set, &Pt { x: 40, y }, true, true);
            assert!(p.dragging() && !p.moving());
            p.sample(&mut set, &Pt { x: 512, y }, false, false);
            assert_eq!(
                [set.amount, set.wind, (set.scale * TREE_H).round()][i],
                [1., 1., 308.][i]
            );
            assert!(!p.dragging());
        }
    }
}

#[cfg(test)]
#[test]
fn panel_fits_smaller_display_and_restores() {
    unsafe {
        let (mut panel, set) = test_panel();
        panel.pos = Pt { x: 1300, y: 380 };
        for (w, h) in [(800, 600), (1920, 1080)] {
            panel.resize(w, h);
            panel.draw(&set, Hit::None);
            assert!(panel.pos.x + panel.cv.w <= w && panel.pos.y + panel.cv.h <= h);
            assert_eq!(panel.cv.px.len(), (panel.cv.w * panel.cv.h) as usize);
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "measure slider repaint time in release mode"]
fn slider_benchmark() {
    unsafe {
        let (mut p, mut set) = test_panel();
        for (i, (_, name)) in SLIDERS.iter().enumerate() {
            p.grab = i as u8 + 2;
            p.draw(&set, Hit::Track(i));
            let start = Instant::now();
            for n in 0..120 {
                let v = (n as f32 / 60. - 1.).abs();
                match i {
                    0 => set.amount = v,
                    1 => set.wind = v,
                    _ => set.scale = 0.65 + 1.55 * v,
                }
                p.draw(&set, Hit::Track(i));
                std::hint::black_box(&p.cv.px);
            }
            println!(
                "{} {:.3} ms",
                name,
                start.elapsed().as_secs_f64() * 1000. / 120.
            );
        }
    }
}
