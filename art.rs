use super::*;

fn tint(a: u32, b: u32, k: f32) -> u32 {
    let k = (k.clamp(0.0, 1.0) * 256.0) as u32;
    let channel =
        |shift: u32| ((((a >> shift) & 255) * (256 - k) + ((b >> shift) & 255) * k) >> 8) << shift;
    channel(0) | channel(8) | channel(16)
}

// The caller marks the dirty bounds of the whole branch or figure once.
fn stroke(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), r: f32, end: f32, color: u32, alpha: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let inv = 1.0 / (dx * dx + dy * dy).max(0.001);
    let m = r.max(end) + 1.0;
    for y in (a.1.min(b.1) - m) as i32..=(a.1.max(b.1) + m) as i32 {
        for x in (a.0.min(b.0) - m) as i32..=(a.0.max(b.0) + m) as i32 {
            let (u, v) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let k = ((u * dx + v * dy) * inv).clamp(0.0, 1.0);
            let d = (u - k * dx).powi(2) + (v - k * dy).powi(2);
            let edge = r + (end - r) * k + 0.5;
            if d < edge * edge {
                cv.blend(x, y, color, alpha * (edge - d.sqrt()).min(1.0));
            }
        }
    }
}
fn glow(cv: &mut Canvas, x: f32, y: f32, r: f32, color: u32, alpha: f32) {
    for j in (y - r) as i32..=(y + r) as i32 {
        for i in (x - r) as i32..=(x + r) as i32 {
            let d = ((i as f32 + 0.5 - x).powi(2) + (j as f32 + 0.5 - y).powi(2)) / (r * r);
            if d < 1.0 {
                cv.blend(i, j, color, alpha * (1.0 - d).powi(3));
            }
        }
    }
}
pub(super) fn flake(cv: &mut Canvas, f: &Flake, amount: f32) {
    let near = ((f.r - 0.61) / 0.83).clamp(0.0, 1.0);
    let r = f.r * (1.08 + 0.28 * amount);
    let light = 0.5 + 0.5 * (f.p * 2.0).sin();
    let a = (0.47 + 0.34 * near + 0.14 * light) * ease((f.y + 1.) / 9.0);
    let c = tint(0xCED6DF, 0xFFFFFF, near + 0.32 * light);
    if near > 0.38 {
        cv.disc(f.x, f.y, 1.55 * r, 0xC2D0E5, 0.11 * a);
    }
    cv.disc(f.x, f.y, r, c, a);
    if near > 0.55 {
        let (u, v) = f.p.sin_cos();
        cv.disc(
            f.x + u * r * 0.93,
            f.y + v * r * 0.73,
            r * 0.60,
            0xFFFFFF,
            0.62 * a,
        );
    }
}
// The same procedurally drawn canopy supplies color, hit tests and snow contact.
// Coordinates below are in the 384 px master, with the stem at (192, 379).
const LIGHTS: [(f32, f32); 9] = [
    (192., 23.),
    (179., 87.),
    (219., 121.),
    (148., 171.),
    (213., 199.),
    (240., 231.),
    (124., 270.),
    (174., 318.),
    (277., 301.),
];

fn spray(cv: &mut Canvas, rng: &mut Rng, base: (f32, f32), tip: (f32, f32), light: f32) {
    let (dx, dy) = (tip.0 - base.0, tip.1 - base.1);
    let dist = dx.hypot(dy).max(1.);
    let (vx, vy) = (dx / dist, dy / dist);
    stroke(cv, base, tip, 2.3, 0.35, 0x102c23, 1.);
    for i in 0..(dist * 1.3) as usize {
        let t = i as f32 / (dist * 1.3);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let a = (base.0 + dx * t, base.1 + dy * t);
        let n = (3. + rng.f() * 7.) * (1. - 0.55 * t);
        let f = 0.28 + rng.f() * 0.98;
        let b = (
            a.0 + n * (vx * f - side * vy),
            a.1 + n * (vy * f + side * vx),
        );
        let k = (0.17 + light * 0.50 + 0.30 * t) * rng.f();
        let col = if k < 0.55 {
            tint(0x051c1b, 0x26704a, k / 0.55)
        } else {
            tint(0x277550, 0xa4bf75, (k - 0.55) * 1.7)
        };
        stroke(cv, a, b, 0.88, 0.17, col, 0.94);
    }
}

fn foliage(cv: &mut Canvas, rng: &mut Rng) {
    stroke(cv, (192., 378.), (192., 28.), 9., 1.2, 0x50301f, 1.);
    stroke(cv, (189., 378.), (191., 38.), 2.2, 0.8, 0x94603a, 0.8);
    for tier in (0..10).rev() {
        let (offset, up, _, span) = branch(2 * tier + 1);
        let half = (offset + span) * 374. / TREE_H;
        let y = 379. - up * 374. / TREE_H;
        let rise = (10. + half * 0.32).min(42.).min(y - 31.);
        // Dark rear boughs, followed by shorter, brighter sprays facing the viewer.
        for depth in 0..3 {
            let count = (half / 10.) as i32 + 3;
            for j in -count..=count {
                let a = (j as f32 + 0.34 * (rng.f() - 0.5)) / count as f32;
                let x = a * half * (1. - depth as f32 * 0.09) * (0.86 + 0.14 * rng.f());
                let front = (1. - a * a).max(0.).sqrt();
                let tip = (
                    192. + x,
                    y + depth as f32 * 5. + front * (half * 0.11 + 8.) + rng.f() * 8.,
                );
                let start = (192. + x * 0.19, y - rise + rng.f() * 9.);
                let len = (tip.0 - start.0).hypot(tip.1 - start.1);
                let steps = (len / 7.) as i32 + 2;
                let point = |t: f32| {
                    (
                        start.0 + (tip.0 - start.0) * t,
                        start.1
                            + (tip.1 - start.1) * t
                            + (t * std::f32::consts::PI).sin() * rise * 0.29,
                    )
                };
                let light = depth as f32 * 0.22 + 0.30 * rng.f() + 0.15 * (1. - a);
                stroke(cv, start, tip, 5., 1., 0x0a3027, 0.95);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let p = point(t);
                    let s = if i % 2 == 0 { 1. } else { -1. };
                    let q = point((t + 0.18).min(1.));
                    let v = 2. + rng.f() * (if tier < 2 { 6. } else { 11. });
                    let end = (q.0 + s * v * (1. - a.abs() * 0.55), q.1 - s * a * v + 2.);
                    spray(cv, rng, p, end, light);
                }
            }
        }
    }
}

fn ornament(cv: &mut Canvas, x: f32, y: f32, r: f32, color: u32) {
    stroke(
        cv,
        (x, y - r - 2.),
        (x, y - r + 1.),
        r * 0.21,
        r * 0.28,
        0xe7b250,
        1.,
    );
    for j in (y - r - 1.) as i32..=(y + r + 1.) as i32 {
        for i in (x - r - 1.) as i32..=(x + r + 1.) as i32 {
            let (a, b) = ((i as f32 + 0.5 - x) / r, (j as f32 + 0.5 - y) / r);
            let d = a * a + b * b;
            if d > 1.2 {
                continue;
            }
            let z = (1. - d).max(0.).sqrt();
            let k = (-0.42 * a - 0.74 * b + 0.64 * z).clamp(0., 1.);
            let mut col = tint(0x230f1d, color, 0.27 + 0.73 * k);
            col = tint(
                col,
                0xffcf83,
                0.47 * (1. - z).powi(3) + 0.3 * (b - 0.45).max(0.),
            );
            col = tint(
                col,
                0xfff8da,
                0.68 * (-7. * ((a + 0.32).powi(2) + (b + 0.49).powi(2))).exp(),
            );
            cv.blend(i, j, col, 0.5 + r * (1. - d.sqrt()));
        }
    }
    cv.disc(x - r * 0.35, y - r * 0.5, r * 0.16, 0xffffff, 0.96);
    cv.disc(x + r * 0.58, y + r * 0.32, r * 0.10, 0xffdb95, 0.73);
}

fn lamp(cv: &mut Canvas, x: f32, y: f32, r: f32) {
    glow(cv, x, y, r * 7., 0xffa719, 0.29);
    glow(cv, x, y, r * 3.4, 0xffc145, 0.88);
    cv.disc(x, y, r, 0xfff7c7, 1.);
    cv.disc(x, y, r * 0.62, 0xffffff, 1.);
}

fn decorate(cv: &mut Canvas, rng: &mut Rng) {
    for (row, (y, half)) in [
        (64., 13.),
        (99., 26.),
        (142., 44.),
        (191., 61.),
        (236., 80.),
        (283., 99.),
        (321., 111.),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = if row % 2 == 0 { 1. } else { -1. };
        let point = |t: f32| (192. + half * t, y + 13. * (1. - t * t) + dir * t * 10.);
        let mut prev = point(-1.);
        let count = (half / 6.) as usize + 1;
        for i in 0..=count {
            let p = point(2. * i as f32 / count as f32 - 1.);
            stroke(cv, prev, p, 0.78, 0.78, 0xd9a74a, 0.84);
            lamp(cv, p.0, p.1, 1.25 + 0.9 * rng.f());
            prev = p;
        }
    }
    for _ in 0..110 {
        let x = 65. + rng.f() * 254.;
        let y = 52. + rng.f() * 294.;
        let i = y as usize * 384 + x as usize;
        if [i, i - 4, i + 4, i - 384 * 3, i + 384 * 3]
            .iter()
            .all(|&p| cv.px[p] >> 24 > 200)
        {
            lamp(cv, x, y, 0.8 + 0.9 * rng.f());
        }
    }
    let colors = [0xe32032, 0xffbc32, 0x1ea4af, 0xb91230];
    for (i, (x, y, r)) in [
        (192., 60., 6.),
        (178., 97., 6.),
        (207., 108., 7.),
        (169., 127., 7.),
        (197., 146., 8.),
        (232., 158., 7.),
        (154., 177., 8.),
        (182., 190., 7.),
        (247., 198., 7.),
        (134., 220., 8.),
        (208., 222., 9.),
        (169., 238., 8.),
        (263., 244., 9.),
        (110., 258., 8.),
        (189., 271., 9.),
        (232., 275., 9.),
        (144., 283., 9.),
        (285., 286., 8.),
        (95., 313., 9.),
        (163., 315., 8.),
        (211., 316., 10.),
        (252., 329., 9.),
        (302., 335., 8.),
        (128., 337., 9.),
    ]
    .into_iter()
    .enumerate()
    {
        ornament(cv, x, y, r, colors[i % 4]);
    }
    for &(x, y) in &LIGHTS[1..] {
        lamp(cv, x, y, 2.4);
    }
    // Each point of the star has a lit and a shaded facet.
    let (x, y) = LIGHTS[0];
    glow(cv, x, y, 33., 0xffba3c, 0.48);
    let vertex = |i: usize| {
        let a = i as f32 * std::f32::consts::PI / 5.;
        let r = if i % 2 == 0 { 18. } else { 8. };
        (x + r * a.sin(), y - r * a.cos())
    };
    for i in 0..10 {
        let (a, b) = (vertex(i), vertex(i + 1));
        let color = [
            0xffef86, 0xf5a21c, 0xffd04b, 0xc66c12, 0xffcf39, 0xe3890b, 0xffe876, 0xe89a1a,
            0xfff19a, 0xffbd20,
        ][i];
        for j in 0..=40 {
            let t = j as f32 / 40.;
            stroke(
                cv,
                (x, y),
                (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
                0.6,
                0.45,
                color,
                1.,
            );
        }
    }
    glow(cv, x, y, 11., 0xfff9ac, 0.69);
}

// One allocation shared by the renderer and collision detection for the process lifetime.
fn master() -> &'static [u32] {
    static IMAGE: std::sync::OnceLock<&'static [u32]> = std::sync::OnceLock::new();
    IMAGE.get_or_init(|| {
        let mut cv = Canvas {
            px: Box::leak(vec![0; 384 * 384].into_boxed_slice()),
            w: 384,
            h: 384,
            dirty: Vec::new(),
        };
        let mut rng = Rng(441891);
        foliage(&mut cv, &mut rng);
        decorate(&mut cv, &mut rng);
        cv.px
    })
}
pub(super) fn fir_hit(x: f32, u: f32) -> bool {
    let col = (192. + x * 374. / TREE_H).round();
    let row = (379. - u * 374. / TREE_H).round();
    (0.0..384.).contains(&col)
        && (0.0..384.).contains(&row)
        && master()[row as usize * 384 + col as usize] >> 24 > 48
}
pub(super) struct Fir {
    size: usize,
    cache: Vec<u32>,
}
impl Fir {
    pub fn new() -> Self {
        Self {
            size: 0,
            cache: Vec::new(),
        }
    }
    fn resample(&mut self, n: usize) {
        if n == self.size {
            return;
        }
        self.size = n;
        self.cache.resize(n * n, 0);
        let src = master();
        let scale = 384. / n as f32;
        for y in 0..n {
            for x in 0..n {
                let mut a = 0;
                let mut b = 0;
                for dy in [0.25, 0.75] {
                    for dx in [0.25, 0.75] {
                        let p = src[((y as f32 + dy) * scale) as usize * 384
                            + ((x as f32 + dx) * scale) as usize];
                        a += p & 0xff00ff;
                        b += (p >> 8) & 0xff00ff;
                    }
                }
                self.cache[y * n + x] = ((a >> 2) & 0xff00ff) | (((b >> 2) & 0xff00ff) << 8);
            }
        }
    }
    pub fn draw(&mut self, cv: &mut Canvas, t: &Tree, tick: u32) {
        let z = t.size();
        let n = (TREE_H * z * 384. / 374.).round() as usize;
        let top = t.y - (379. * n as f32 / 384.).round();
        let pad = n as f32 * 0.5 + 26.;
        if t.y < 0.
            || t.covers
                .iter()
                .any(|r| in_rect(r, t.x - pad, top) && in_rect(r, t.x + pad, t.y))
        {
            return;
        }
        self.resample(n);
        cv.mark(t.x - pad, top - 7., t.x + pad, t.y + 5.);
        for j in 0..n {
            let y = top.round() as i32 + j as i32;
            if y < 0 || y >= cv.h {
                continue;
            }
            let u = (t.y - y as f32) / z;
            let left = t.axis(u) - n as f32 * 0.5;
            let ix = left.floor() as i32;
            let f = ((left - ix as f32) * 256.) as u32;
            let row = &self.cache[j * n..(j + 1) * n];
            for i in (n / 8).max(1)..(n - n / 8) {
                let x = ix + i as i32;
                if x < 0 || x >= cv.w {
                    continue;
                }
                let (a, b) = (row[i], row[i - 1]);
                if a | b == 0 {
                    continue;
                }
                let mix = |a: u32, b: u32| {
                    (((a & 0xff00ff) * (256 - f) + (b & 0xff00ff) * f) >> 8) & 0xff00ff
                };
                cv.px[(y * cv.w + x) as usize] = mix(a, b) | (mix(a >> 8, b >> 8) << 8);
            }
        }
        let time = tick as f32 / HZ;
        for (k, (x, y)) in LIGHTS.into_iter().enumerate() {
            let u = (379. - y) * TREE_H / 374.;
            glow(
                cv,
                t.axis(u) + (x - 192.) * z * TREE_H / 374.,
                t.y - u * z,
                6. * z,
                0xffbf48,
                0.14 + 0.09 * (time * 1.9 + k as f32 * 2.3).sin(),
            );
        }
        for (i, &amount) in t.load.iter().enumerate() {
            if amount < 0.02 {
                continue;
            }
            let (offset, _, side, len) = branch(i);
            let count = (len * z * 1.4).ceil() as i32;
            for j in 0..count {
                let q = (j as f32 + 0.5) / count as f32;
                let Some(u) = branch_height(i, q) else {
                    continue;
                };
                let x = t.axis(u) + (offset + side * q * len) * z;
                let y = t.y - u * z;
                let shape = (q * std::f32::consts::PI).sin().sqrt()
                    * (0.81 + 0.19 * (q * 16. + i as f32).sin());
                let r = (0.27 + 1.68 * amount) * z * shape;
                let a = (amount * 1.6).min(0.84);
                cv.disc(x, y, r, 0xa0b1bd, a * 0.7);
                cv.disc(x, y - 0.48 * r, r * 0.82, 0xf4f8fa, a);
            }
        }
    }
}
// Flecks are locked to local snow coordinates, so they rotate with the ball.
pub(super) fn grain(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x87432A43) ^ (y as u32).wrapping_mul(0x5298BDA1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85ebca6b);
    let v = 225 + ((h >> 24) % 14);
    (v << 16) | (v << 8) | (v + 1)
}
pub(super) fn snowball(cv: &mut Canvas, b: &Ball) {
    let (x, y, r) = (b.x, b.y, b.r);
    cv.mark(x - r - 2.0, y - r - 2.0, x + r + 2.0, y + r + 2.0);
    let (sn, cs) = b.angle.sin_cos();
    let scale = 1.0 / r;
    for j in (y - r - 2.0) as i32..=(y + r + 2.0) as i32 {
        for i in (x - r - 2.0) as i32..=(x + r + 2.0) as i32 {
            let (dx, dy) = (i as f32 + 0.5 - x, j as f32 + 0.5 - y);
            let u = cs * dx + sn * dy;
            let v = cs * dy - sn * dx;
            let a = u * scale;
            let c = v * scale;
            let rim = r
                * (1.0
                    + 0.028 * (3.0 * a * a * c - c * c * c)
                    + 0.022 * (a * a - c * c)
                    + 0.014 * (4.0 * a * c * (a * a - c * c)));
            let d = (dx * dx + dy * dy).sqrt();
            if d > rim + 0.5 {
                continue;
            }
            let col = grain(u.floor() as i32 + b.id as i32 * 17, v.floor() as i32);
            let shadow = (dy * 0.65 + dx * 0.25) * scale;
            let rgb = if shadow < 0.0 {
                tint(col, 0xFFFFFF, -0.33 * shadow)
            } else {
                tint(col, 0xC1C6CD, shadow * 0.38)
            };
            cv.blend(i, j, rgb, rim + 0.5 - d);
        }
    }
}
pub(super) fn twigs(cv: &mut Canvas, b: &Ball) {
    let (x, y, r) = (b.x, b.y, b.r);
    let progress = if b.join == 0 {
        1.0
    } else {
        ease((b.join as f32 - 14.0) / 24.0)
    };
    if progress <= 0.01 {
        return;
    }
    let reach = progress + 0.14 * (progress * std::f32::consts::PI).sin();
    let t = (r * 0.063).max(0.74);
    cv.mark(x - 2.0 * r, y - r, x + 2.0 * r, y + r);
    for s in [-1.0, 1.0] {
        let tip = |dx: f32, dy: f32| {
            (
                x + s * r * (0.85 + (dx - 0.85) * reach),
                y + r * (-0.11 + (dy + 0.11) * reach + 0.19 * (1. - progress)),
            )
        };
        let joint = tip(1.18, -0.37);
        stroke(
            cv,
            (x + s * r * 0.85, y - r * 0.11),
            joint,
            t * 1.28,
            t,
            0x54443A,
            1.0,
        );
        for (dx, dy) in [(1.47, -0.48), (1.32, -0.71), (1.13, -0.67)] {
            stroke(cv, joint, tip(dx, dy), t, t * 0.55, 0x493B35, 1.0);
        }
    }
}
pub(super) fn face(cv: &mut Canvas, b: &Ball, tick: u32, wind: f32) {
    let (x, y, r) = (b.x, b.y, b.r);
    let (yaw, up) = (b.look_x, b.look_y);
    let cx = x + 0.28 * r * yaw;
    let cy = y - 0.21 * r * up;
    let blink = tick.wrapping_add(79u32.wrapping_mul(b.id)) % 527;
    let eye = (r * 0.114).max(0.81);
    cv.mark(x - 1.6 * r, y - r, x + 1.6 * r, y + 2.7 * r);
    for side in [-1.0, 1.0] {
        let ex = cx + side * r * 0.345 * (1.0 - 0.15 * yaw * yaw);
        let ey = cy - r * 0.245 + side * r * 0.035 * yaw;
        if blink < 11 {
            stroke(
                cv,
                (ex - eye, ey),
                (ex + eye, ey),
                0.54,
                0.54,
                0x3B3633,
                1.0,
            );
        } else {
            cv.disc(ex, ey, eye, 0x373432, 1.0);
            if eye > 1.35 {
                cv.disc(ex - 0.32, ey - 0.51, 0.34, 0xFFFAF5, 0.72);
            }
        }
    }
    let nose = (cx + 0.045 * r * yaw, cy + 0.032 * r);
    let end = (cx + 0.69 * r * yaw, cy + r * (0.077 - 0.42 * up));
    stroke(cv, nose, end, (r * 0.122).max(0.86), 0.44, 0xD87042, 1.0);
    stroke(
        cv,
        (nose.0, nose.1 - 0.45),
        end,
        r * 0.077,
        0.25,
        0xF79D63,
        0.94,
    );
    if b.style % 6 != 0 {
        let color =
            [0xD96846, 0xBD3837, 0x1969A3, 0x297555, 0x9864AE, 0xDEA044][(b.style % 6) as usize];
        let y = y + 0.78 * r;
        let tail =
            x + r * 0.55 + (wind * 1.4 + 0.51 * (tick as f32 * 0.032).sin()).clamp(-2.2, 2.2);
        stroke(
            cv,
            (x + 0.42 * r, y),
            (tail, y + 1.04 * r),
            0.235 * r,
            0.20 * r,
            color,
            1.0,
        );
        stroke(
            cv,
            (x - 0.61 * r, y - 0.08 * r),
            (x + 0.62 * r, y + 0.025 * r),
            r * 0.21,
            r * 0.22,
            color,
            1.0,
        );
        stroke(
            cv,
            (x - 0.6 * r, y - 0.17 * r),
            (x + 0.61 * r, y - 0.05 * r),
            r * 0.062,
            r * 0.062,
            0xFFF1CD,
            0.26,
        );
    }
}

#[cfg(test)]
mod tree_tests {
    use super::*;

    #[test]
    fn fir_pixels_are_premultiplied_and_stable() {
        let image = master();
        assert_eq!(image.len(), 384 * 384);
        assert!(std::ptr::eq(image, master()));
        for &pixel in image {
            let alpha = pixel >> 24;
            assert!([0, 8, 16]
                .into_iter()
                .all(|shift| (pixel >> shift) & 255 <= alpha));
        }
        assert!(!fir_hit(-60., 105.));
        assert!(fir_hit(0., 75.));
    }

    #[test]
    fn snow_lands_on_visible_needles_on_each_branch() {
        for i in 0..20 {
            let (x, _, side, len) = branch(i);
            let mut hits = 0;
            for j in 0..24 {
                let q = (j as f32 + 0.5) / 24.;
                if let Some(y) = branch_height(i, q) {
                    assert!(fir_hit(x + side * len * q, y));
                    hits += 1;
                }
            }
            assert!(hits >= 16, "branch {i}: {hits}/24");
        }
    }
}
