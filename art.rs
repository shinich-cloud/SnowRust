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
fn star(cv: &mut Canvas, x: f32, y: f32, angle: f32, t: f32) {
    glow(cv, x, y, 17.0, 0xFFAC32, 0.29 + 0.07 * (t * 2.6).cos());
    let point = |i: i32| {
        let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5) + angle;
        let r = if i % 2 == 0 { 8.8 } else { 3.95 };
        (a.cos() * r, a.sin() * r)
    };
    for j in -10..=10 {
        for i in -10..=10 {
            let (px, py) = (x as i32 + i, y as i32 + j);
            let (a, b) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
            let mut p = (b.atan2(a) + std::f32::consts::FRAC_PI_2 - angle)
                .rem_euclid(std::f32::consts::TAU)
                * 5.0
                / std::f32::consts::PI;
            p = p.min(9.999);
            let k = p.floor() as i32;
            let (u, v) = point(k);
            let (du, dv) = point(k + 1);
            let d = ((du - u) * (b - v) - (dv - v) * (a - u))
                / ((du - u).powi(2) + (dv - v).powi(2)).sqrt();
            let col = [
                0xFFD357, 0xFFF1A0, 0xF7A934, 0xFFE070, 0xDF8326, 0xFFBD42, 0xFFED86, 0xFFCC46,
                0xFFFADB, 0xFFEC89,
            ][k as usize];
            cv.blend(px, py, col, 0.5 + d);
        }
    }
    cv.disc(x - 0.65, y - 0.65, 1.15, 0xFFFFEA, 0.94);
}
fn ornament(cv: &mut Canvas, x: f32, y: f32, r: f32, colors: (u32, u32)) {
    stroke(
        cv,
        (x, y - r - 1.8),
        (x, y - r + 0.6),
        0.74,
        1.0,
        0xF5BB58,
        1.0,
    );
    cv.disc(x + 0.5, y + 0.9, r + 0.42, 0x081D1B, 0.68);
    cv.disc(x, y, r, colors.0, 1.0);
    cv.disc(x - r * 0.12, y - r * 0.17, r * 0.82, colors.1, 1.0);
    cv.disc(x - r * 0.32, y - r * 0.41, r * 0.245, 0xFFF4DC, 0.93);
    cv.disc(x + r * 0.27, y + r * 0.52, r * 0.17, colors.1, 0.94);
}

pub(super) fn flake(cv: &mut Canvas, f: &Flake, amount: f32) {
    let near = ((f.r - 0.61) / 0.83).clamp(0.0, 1.0);
    let r = f.r * (1.08 + 0.28 * amount);
    let light = 0.5 + 0.5 * (f.p * 2.0).sin();
    let a = (0.47 + 0.34 * near + 0.14 * light) * ease(f.y / 50.0);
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
// Project each drooping bough from a helical arrangement on a tapered trunk.
// The seed is fixed. Changes to the snow load don't reshuffle the needles.
fn canopy(cv: &mut Canvas, tree: &Tree) {
    let z = tree.size();
    let at = |x: f32, h: f32| (tree.x + x * z, tree.y - h * z);
    let mut rng = Rng(0xe8712b03);
    stroke(
        cv,
        at(0., 4.),
        at(0., 127.),
        3.8 * z,
        0.45 * z,
        0x392419,
        1.,
    );
    for i in -3..=3 {
        let x = i as f32;
        stroke(
            cv,
            at(x, 1.8 + rng.f() * 2.),
            at(x * 0.52, 41.),
            0.62 * z,
            0.23 * z,
            tint(0x231814, 0x986338, 0.8 * rng.f() - x * 0.09),
            1.,
        );
    }
    // Staggered whorls: open space between boughs, uneven new growth,
    // an off-centre leader and longer lower branches on the windward side.
    let mut limbs = Vec::with_capacity(108);
    let whorls = [
        (27., 43., 0.93, 0.66),
        (34., 36., 0.72, 1.12),
        (46., 37., 1.12, 0.72),
        (54., 31., 0.61, 1.12),
        (66., 30., 1.08, 0.85),
        (72., 22., 0.92, 1.18),
        (84., 22., 0.77, 1.19),
        (95., 19., 1.09, 0.70),
        (100., 13., 0.85, 1.16),
        (110., 12., 1.13, 0.77),
        (118., 8., 0.74, 1.17),
        (125., 4., 0.84, 1.06),
    ];
    for (i, (origin, radius, left, right)) in whorls.into_iter().enumerate() {
        for n in 0..9 {
            let h = origin + 6.0 * (rng.f() - 0.5);
            let f = ((129. - h) / 102.).clamp(0., 1.);
            let theta = i as f32 * 2.17 + n as f32 * 0.69813 + 0.38 * (rng.f() - 0.5);
            let (sx, sz) = theta.sin_cos();
            let side = if sx < 0. { left } else { right };
            let length = (radius * side * (0.69 + 0.44 * rng.f())).min(43.5);
            let lean = 1.8 * (0.079 * h).sin() + 3.6 * (1. - f).powi(2) - 1.0;
            let depth = length * sz;
            let tier = if h < 55. {
                0
            } else if h < 82. {
                1
            } else if h < 105. {
                2
            } else {
                3
            };
            let snow = tree.load[2 * tier + usize::from(sx > 0.)];
            let drop = length * (0.14 + 0.22 * rng.f()) + snow * 2.6 - 3.8 * (1. - f);
            let drop = drop.min(h - 12.);
            limbs.push((depth + 0.16 * h, h, f, sx, sz, length, lean, drop, snow));
        }
    }
    limbs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, h, f, sx, sz, len, lean, drop, snow) in limbs {
        let az = 0.22 * (rng.f() - 0.5);
        let bend = (rng.f() - 0.5) * 6.4;
        let branch = |q: f32| {
            let lateral = lean + len * q * (sx + az * q) + bend * q * (1. - q);
            let height = h - drop * q * (1.68 - 0.68 * q) - len * q * sz * 0.14
                + q.powi(5) * (1.2 + 2.4 * f);
            at(lateral, height)
        };
        let light = (0.45 + 0.16 * sz - 0.19 * sx + 0.24 * (rng.f() - 0.5)).clamp(0.08, 0.94);
        let thick = z * (0.6 + 1.15 * f);
        for n in 0..5 {
            let u = n as f32 * 0.2;
            stroke(
                cv,
                branch(u),
                branch(u + 0.2),
                thick * (1. - u),
                thick * (0.82 - u),
                0x10241A,
                1.,
            );
        }
        let count = (6. + len * 0.33) as usize;
        for k in 0..count {
            let q = (k as f32 + 0.37) / count as f32;
            let (x, y) = branch(q);
            for sign in [-1.0f32, 1.] {
                let extent = z * (2.4 + 8.6 * f.sqrt()) * (0.53 + 0.78 * rng.f()) * (1. - 0.49 * q);
                let dx = extent * (0.42 * sx + sign * (0.28 + 0.42 * sz.abs() + 0.21 * rng.f()));
                let dy = extent
                    * (0.11 + 0.57 * f - 0.73 * sign * sx - 0.49 * q * q + 0.39 * (rng.f() - 0.5));
                let foliage = light * (0.40 + 0.64 * q) + 0.22 * rng.f() - 0.16 * dy / extent;
                let mid = (x + dx * 0.52, y + dy * 0.60 + 0.46 * z);
                let end = (x + dx, y + dy - 0.65 * z);
                let green = tint(0x071916, 0x497C57, foliage);
                stroke(cv, (x, y), mid, z * (0.84 + 0.45 * f), 0.76 * z, green, 1.);
                stroke(cv, mid, end, 0.86 * z, 0.08, green, 1.);
                for n in 0..8 {
                    let p = (n as f32 + 0.5) / 8.;
                    let v = if n % 2 == 0 { 1. } else { -1. };
                    let px = x + p * dx;
                    let py = y + p * dy + z * p * (1.9 - 2.55 * p);
                    let length = (1.25 + 1.65 * rng.f()) * z;
                    let ex = px + length * (dx / extent * 0.8 + v * dy / extent * 0.7);
                    let ey = py + length * (dy / extent * 0.62 - v * dx / extent * 0.94 - 0.18);
                    let sun = foliage * (0.53 + 0.48 * rng.f()) + 0.22 * (py - ey) / length;
                    let needle = tint(0x051E19, if sign < 0. { 0xA5BA83 } else { 0x78A88F }, sun);
                    stroke(cv, (px, py), (ex, ey), 0.33 * z, 0.04, needle, 0.97);
                }
                if snow > 0.02 && q > 0.43 && q < 0.94 && sign * sx > 0.0 {
                    let r = (1.05 + 0.66 * f) * snow * z;
                    stroke(
                        cv,
                        (x, y - z * 0.3),
                        (mid.0, mid.1 - z * 0.56),
                        r,
                        r * 0.67,
                        0x96ACBC,
                        0.88,
                    );
                    stroke(
                        cv,
                        (x, y - z * 0.96),
                        (mid.0, mid.1 - z * 1.21),
                        r * 0.83,
                        r * 0.50,
                        0xE7F0F3,
                        0.93,
                    );
                }
            }
        }
    }
}
// Rebuild the projected needles only when the scale or snow load changes.
// The animated trunk, flexible tips and ornaments still follow the simulation.
pub(super) struct Fir {
    image: Canvas,
    scale: f32,
    snow: [f32; 8],
}
impl Fir {
    pub fn new() -> Self {
        let (w, h) = (280, 330);
        Self {
            image: Canvas {
                px: Box::leak(vec![0u32; w * h].into_boxed_slice()),
                w: w as i32,
                h: h as i32,
                dirty: Vec::new(),
            },
            scale: 0.0,
            snow: [0.0; 8],
        }
    }
    pub fn draw(&mut self, cv: &mut Canvas, tree: &Tree, tick: u32) {
        let z = tree.size();
        let t = tick as f32 / HZ;
        let base = tree.y;
        let w = 59.0 * z + 22.0;
        cv.mark(tree.x - w, base - 141.0 * z - 20.0, tree.x + w, base + 2.0);
        if tree.covers.iter().any(|r| {
            in_rect(r, tree.x - w, base - 141.0 * z - 20.0) && in_rect(r, tree.x + w, base - 1.0)
        }) {
            return;
        }
        if z != self.scale || self.snow != tree.load {
            self.image.px.fill(0);
            self.image.dirty.clear();
            canopy(
                &mut self.image,
                &Tree {
                    x: 140.0,
                    y: 325.0,
                    scale: z,
                    load: tree.load,
                    ..Default::default()
                },
            );
            self.scale = z;
            self.snow = tree.load;
        }
        let width = (58.0 * z).ceil() as i32;
        for row in -2..(TREE_H * z).ceil() as i32 {
            let y = base.round() as i32 - row;
            if y < 0 || y >= cv.h {
                continue;
            }
            let u = row as f32 / z;
            let offset = tree.axis(u) + u.clamp(0.0, 100.0) * 0.005 * (1.7 * t + u * 0.053).sin();
            let x = offset.floor() as i32;
            let l = (-width).max(-x);
            let r = width.min(cv.w - x);
            if r <= l {
                continue;
            }
            let f = ((offset - x as f32) * 256.0) as u32;
            let src = ((325 - row) * 280 + 140 + l) as usize;
            let dst = (y * cv.w + x + l) as usize;
            let blend = |a: u32, b: u32| {
                let mask = 0x00ff00ff;
                let lerp = |a: u32, b: u32| (((a & mask) * (256 - f) + (b & mask) * f) >> 8) & mask;
                lerp(a, b) | (lerp(a >> 8, b >> 8) << 8)
            };
            for k in 0..(r - l) as usize {
                cv.px[dst + k] = blend(self.image.px[src + k], self.image.px[src + k - 1]);
            }
        }
        let at = |up: f32, dx: f32| (tree.axis(up) + dx * z, base - up * z);
        // Anchor ornaments and lights to opaque foliage, even on sparse branches.
        let anchor = |up: f32, mut dx: f32| {
            let y = (325. - up * z).round().clamp(0., 329.) as usize;
            for _ in 0..12 {
                let x = (140. + dx * z).round().clamp(0., 279.) as usize;
                if self.image.px[y * 280 + x] >> 24 > 162 {
                    break;
                }
                dx *= 0.92;
            }
            at(up, dx)
        };
        // A loose strand winds behind the trunk and reappears between branches.
        let mut rng = Rng(93456);
        for i in 0..93 {
            let theta = i as f32 * 0.398 + 0.64 + rng.f() * 0.32;
            let (sx, sz) = theta.sin_cos();
            let h = 16.2 + i as f32 * 1.13 + 6.3 * rng.f() - sz * 4.2;
            let xoff = (129. - h) * 0.323 * sx + 2.0 * (0.071 * h).sin() + 1.4 * (rng.f() - 0.5);
            if sz < -0.19 || h < 15. {
                continue;
            }
            let (x, y) = anchor(h, xoff);
            let c = if i % 4 == 0 { 0xFF9D39 } else { 0xFFCA63 };
            let l = (0.62 + 0.27 * (1.35 * t + theta * 3.3).sin() + 0.11 * rng.f())
                * (0.68 + 0.32 * sz);
            glow(cv, x, y, z * 4.9, c, l * 0.35);
            glow(cv, x, y, z * 2.3, 0xFFBF57, l * 0.84);
            cv.disc(x, y, z * 0.58, 0xFFF8CE, l + 0.32);
        }
        for (id, (x0, h, size)) in [
            (-25., 19., 2.4),
            (5., 22., 2.1),
            (21., 30., 2.6),
            (-9., 34., 2.9),
            (-21., 50., 2.25),
            (10., 51., 2.3),
            (-4., 64., 1.9),
            (15., 73., 2.35),
            (-11., 84., 2.4),
            (4., 92., 2.0),
            (-2., 108., 1.8),
        ]
        .into_iter()
        .enumerate()
        {
            let (x, y) = anchor(h, x0 - 0.21 * tree.speed + 0.32 * (1.9 * t + h).sin());
            stroke(
                cv,
                (x, y - z * size),
                (x + 0.22 * tree.speed * z, y - z * (size + 2.5)),
                0.26 * z,
                0.20 * z,
                0xA98C59,
                0.8,
            );
            ornament(
                cv,
                x,
                y,
                size * z,
                [
                    (0x530F15, 0xB7272E),
                    (0x744717, 0xDEB673),
                    (0x691F15, 0xDD4230),
                ][id % 3],
            );
        }
        star(
            cv,
            tree.axis(131.0) + 1.8 * z,
            base - 131.0 * z,
            tree.bend * 0.008,
            t,
        );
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
