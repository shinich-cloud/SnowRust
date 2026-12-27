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

pub(super) fn draw_tree(cv: &mut Canvas, tree: &Tree, tick: u32) {
    let t = tick as f32 / HZ;
    let base = tree.y;
    cv.mark(
        tree.x - 66.0,
        base - TREE_H - 15.0,
        tree.x + 66.0,
        base + 2.0,
    );
    stroke(
        cv,
        (tree.x, base - 5.0),
        (tree.x, base - 29.0),
        5.0,
        3.2,
        0x593528,
        1.0,
    );
    stroke(
        cv,
        (tree.x - 2.0, base - 4.0),
        (tree.x - 2.0, base - 23.0),
        1.5,
        0.55,
        0xB3794A,
        0.92,
    );
    stroke(
        cv,
        (tree.x - 6.0, base - 2.0),
        (tree.x + 6.0, base - 2.0),
        1.9,
        1.9,
        0x72432C,
        1.0,
    );
    // Stable branch seed keeps the needle pattern fixed while the trunk flexes.
    let mut rng = Rng(0xCC18A34F);
    for (i, (lo, hi, w)) in TIERS.into_iter().enumerate() {
        let scale = (w / 40.6).sqrt();
        let swish = tree.speed * 0.28 + tree.bend * 0.065 * (t * 2.4 + i as f32).sin();
        for row in 0..(hi - lo).ceil() as usize {
            let up = lo + row as f32;
            let k = (hi - up) / (hi - lo);
            let half = w * 0.84 * k.powf(0.84);
            let axis = tree.axis(up);
            for x in (axis - half) as i32..=(axis + half) as i32 {
                let s = (x as f32 - axis) / w;
                let c = tint(0x08382E, 0x207054, 0.58 - s * 0.37 - 0.45 * k);
                cv.blend(x, (base - up) as i32, c, 1.0);
            }
        }
        for tier in 0..4 {
            let mix = tier as f32 / 4.0;
            let width = w * (1.0 - 0.84 * mix);
            let floor = lo + mix * (hi - lo) * 0.97;
            let count = if tier == 0 { 5 } else { 3 };
            for side in [-1.0f32, 1.0] {
                let snow = tree.load[2 * i + usize::from(side > 0.0)];
                for j in (0..count).rev() {
                    let f = (j as f32 + 0.59) / count as f32;
                    let span = (width * (f + 0.055) + rng.f() * 1.9) * side;
                    let tip = floor + (f - 0.65) * 6.0 * scale + 2.8 * rng.f() - snow * 1.6
                        + side * swish * f;
                    let start = (tip + (12.5 + f * 5.5) * scale).min(hi);
                    let root = tree.axis(start) + span * 0.26;
                    let point = |q: f32| {
                        let up =
                            start + (tip - start) * q - 2.4 * (q * std::f32::consts::PI).sin() * f;
                        (root + (tree.axis(up) + span - root) * q, base - up)
                    };
                    let mid = point(0.54);
                    let shade = 0.27 + 0.46 * rng.f() - 0.14 * side;
                    let main = tint(0x0B4338, 0x267957, shade);
                    let lit = tint(0x206B4D, 0x5FA57B, shade);
                    stroke(cv, point(0.0), mid, 4.9 * scale, 4.1 * scale, 0x092F29, 1.0);
                    stroke(cv, mid, point(1.0), 4.35 * scale, 0.48, 0x0A352D, 1.0);
                    stroke(cv, point(0.0), mid, 4.6 * scale, 3.8 * scale, main, 1.0);
                    stroke(cv, mid, point(0.99), 3.85 * scale, 0.2, main, 1.0);
                    for k in 0..7 {
                        let q = 0.16 + k as f32 * 0.114;
                        let (x, y) = point(q);
                        let len = scale * (1.0 - q * 0.6) * (4.0 + rng.f() * 3.8);
                        for d in [-1.0, 1.0] {
                            let end = (
                                x + side * len * (0.25 * f + 0.85 * d),
                                y + len * (0.69 - 0.35 * f * d),
                            );
                            stroke(
                                cv,
                                (x, y - 1.0),
                                end,
                                1.45 * scale,
                                0.15,
                                if d > 0.0 { lit } else { main },
                                0.92,
                            );
                        }
                    }
                    if snow > 0.01 || j == count - 1 {
                        let m = (snow + if j == count - 1 { 0.22 } else { 0.0 }).min(1.0);
                        let (x, y) = point(0.32);
                        let (u, v) = point(0.70);
                        stroke(
                            cv,
                            (x + side * 2.2, y - 2.3),
                            (u + side * 1.8, v - 1.6),
                            2.9 * m,
                            2.2 * m,
                            0xCBDDE1,
                            0.98,
                        );
                        stroke(
                            cv,
                            (x + side * 2.2, y - 3.0),
                            (u + side * 1.8, v - 2.4),
                            2.26 * m,
                            1.4 * m,
                            0xF6FBFC,
                            0.98,
                        );
                    }
                }
            }
        }
        let garland = |s: f32| {
            let up = lo + 8.0 + 6.0 * s * s + 2.8 * s * if i % 2 == 0 { 1.0 } else { -1.0 };
            (tree.axis(up) + s * w * 0.76, base - up)
        };
        for j in 0..18 {
            stroke(
                cv,
                garland(j as f32 / 9.0 - 1.0),
                garland((j + 1) as f32 / 9.0 - 1.0),
                0.51,
                0.51,
                0xCB9940,
                0.88,
            );
        }
        let n = [9, 7, 6, 4][i];
        for k in 0..n {
            let (x, y) = garland(2.0 * k as f32 / (n - 1) as f32 - 1.0);
            let phase = k as f32 * 2.31 + i as f32 * 1.74;
            let light = 0.5 + 0.5 * (t * 2.5 + phase).sin();
            glow(cv, x, y, 5.8, 0xFFB437, 0.22 + 0.41 * light);
            cv.disc(x, y, 0.91 + light * 0.48, 0xFFF4AB, 0.94);
            cv.disc(x - 0.22, y - 0.25, 0.7, 0xFFFFFF, 0.94);
        }
        const TRIM: [&[(f32, f32, f32, usize)]; 4] = [
            &[
                (-0.65, 3.8, 3.5, 0),
                (0.56, 5.7, 3.9, 2),
                (-0.19, 17.0, 3.8, 1),
                (0.18, 1.0, 3.2, 0),
            ],
            &[
                (-0.44, 4.0, 3.6, 2),
                (0.32, 15.0, 3.7, 0),
                (0.64, 4.0, 3.0, 1),
            ],
            &[(-0.38, 14.0, 3.3, 0), (0.23, 2.0, 3.6, 1)],
            &[
                (0.04, 14.0, 2.8, 1),
                (-0.40, 2.0, 3.2, 0),
                (0.52, 3.0, 2.6, 2),
            ],
        ];
        for &(dx, up, size, kind) in TRIM[i] {
            let pos = lo + up;
            ornament(
                cv,
                tree.axis(pos) + dx * w - tree.speed * 0.26,
                base - pos,
                size,
                [
                    (0xAA1631, 0xFF4946),
                    (0xB36B15, 0xFFD459),
                    (0x21558B, 0x55CBE8),
                ][kind],
            );
        }
    }
    star(cv, tree.axis(132.0), base - 132.0, tree.bend * 0.008, t);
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
    let t = (r * 0.063).max(0.74);
    cv.mark(x - 2.0 * r, y - r, x + 2.0 * r, y + r);
    for s in [-1.0, 1.0] {
        let joint = (x + s * r * 1.18, y - r * 0.37);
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
            stroke(
                cv,
                joint,
                (x + s * r * dx, y + r * dy),
                t,
                t * 0.55,
                0x493B35,
                1.0,
            );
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
