use super::*;

pub(super) const HZ: f32 = 120.0;
pub(super) const DT: f32 = 30.0 / HZ; // velocities in pixels per 1/30 second
pub(super) const MAXR: f32 = 22.0;
pub(super) const SEED: f32 = 7.5;
pub(super) const TREE_H: f32 = 140.0;
const PACK: f32 = 0.78;
pub(super) const AIR: usize = usize::MAX;

#[derive(Default)]
pub(super) struct Clock {
    credit: f64,
}
impl Clock {
    pub fn steps(&mut self, elapsed: f64) -> usize {
        self.credit += elapsed.min(0.075) * HZ as f64;
        let n = (self.credit + 1e-9).floor();
        self.credit -= n;
        n as usize
    }
}

#[derive(Default)]
pub(super) struct Weather {
    pub flakes: Vec<Flake>,
    time: f64,
    credit: f32,
    spread: f32,
    pub wind: f32,
}
impl Weather {
    pub fn advance(&mut self, amount: f32, gust: f32, width: f32, height: f32, rng: &mut Rng) {
        self.time += 1.0 / HZ as f64;
        let t = (self.time % 6283.185307179586) as f32;
        self.wind =
            gust * (1.5 * (0.34 * t).sin() + 0.74 * (0.91 * t).sin() + 0.35 * (1.63 * t).cos());
        let limit = (amount * FLAKES as f32).round() as usize;
        // Continuous flux. Existing flakes finish their descent after a slider change.
        let start = 0.17 * (0.4 / amount.max(0.4));
        let ramp = start + (1.0 - start) * ease((self.time / 13.0) as f32);
        let flux = limit as f32 * 54.0 / height.max(300.0);
        if self.flakes.len() >= limit {
            self.credit = 0.0;
        } else {
            self.credit += flux * ramp / HZ;
        }
        while self.credit >= 1.0 && self.flakes.len() < limit {
            self.credit -= 1.0;
            self.spread = spread(self.spread);
            let r = 0.61 + 0.83 * rng.f().powi(2);
            self.flakes.push(Flake {
                x: ((self.spread + rng.f() * 0.06) % 1.0) * width,
                y: -r - rng.f() * 5.0,
                r,
                p: rng.f() * std::f32::consts::TAU,
                vx: self.wind,
                vy: 0.62 + 0.82 * r,
            });
        }
        for f in &mut self.flakes {
            // Nearby crystals share a moving current but flutter independently.
            f.p = (f.p + (0.8 + 0.66 * f.r) / HZ) % std::f32::consts::TAU;
            let phase = f.p;
            let current = (t * 0.63 + f.x * 0.006 + f.y * 0.009).sin();
            let (sway, lift) = phase.sin_cos();
            let air =
                self.wind * (0.78 + 0.27 * current) + 0.28 * current + (0.58 - 0.16 * f.r) * sway;
            let terminal = 0.67 + 1.16 * f.r + 0.15 * lift + 0.12 * current;
            f.vx += (air - f.vx) * DT / (4.0 + 5.0 * f.r);
            f.vy += (terminal - f.vy) * DT / (3.0 + 3.0 * f.r);
            f.x += DT * f.vx;
            if f.x < 0.0 {
                f.x += width;
            } else if f.x >= width {
                f.x -= width;
            }
            f.y += DT * f.vy;
        }
    }

    pub fn settle(
        &mut self,
        surf: &[Surface],
        heaps: &mut HashMap<usize, Vec<f32>>,
        rng: &mut Rng,
        floor: f32,
        tree: Option<&mut Tree>,
    ) {
        let mut tree = tree;
        self.flakes.retain(|f| {
            let bottom = f.y + f.r;
            let old = bottom - DT * f.vy;
            if let Some(t) = tree.as_deref_mut() {
                if t.catch(f.x, bottom, old) {
                    return false;
                }
            }
            for (i, s) in surf.iter().enumerate() {
                if bottom < s.y - MAXH
                    || old > s.y
                    || f.x < s.l
                    || f.x >= s.r
                    || !visible(surf, i, f.x)
                {
                    continue;
                }
                let Some(h) = heaps.get_mut(&s.key) else {
                    continue;
                };
                let top = s.y - depth(s, h, f.x);
                if old <= top && bottom >= top && (s.key == 0 || rng.f() < 0.45) {
                    let c = ((f.x - s.l) / STEP).round() as usize;
                    let col = c.min(h.len() - 1);
                    // Broader, wind-shaped ridges build where crystals land, tapering near capacity.
                    let ridge = if s.key == 0 {
                        8.6 + 1.7 * (f.x / 55.0).sin() + 1.2 * (f.x / 17.0).cos()
                    } else {
                        capacity(col, s.key)
                    };
                    let fill = (1.0 - (h[col] / ridge).powi(3)).max(0.0);
                    let mut mass = (3.6 + f.r * 6.2) * fill * if s.key == 0 { 1.0 } else { 1.6 };
                    // Wind spreads the first dusting over a wide section of the sill.
                    if s.key != 0 && h[col] < 2.0 {
                        let lo = col.saturating_sub(38);
                        let hi = (col + 39).min(h.len());
                        let share = mass * 0.88 / (hi - lo) as f32;
                        for v in &mut h[lo..hi] {
                            *v = (*v + share).min(MAXH);
                        }
                        mass *= 0.12;
                    }
                    for d in -3i32..=3 {
                        let k = (col as i32 + d * 2).clamp(0, h.len() as i32 - 1) as usize;
                        deposit(h, k, mass * (4 - d.abs()) as f32 / 16.0);
                    }
                    return false;
                }
            }
            bottom < floor
        });
    }
}

// Fixed in local coordinates, so moving a window never changes its profile.
fn capacity(col: usize, key: usize) -> f32 {
    let x = col as f32 * STEP + (key % 983) as f32;
    (7.6 + 2.85 * (x / 48.).sin()
        + 2.25 * (x / 18.3).sin()
        + 1.4 * (x / 8.7).cos()
        + 0.7 * (x / 4.8).sin())
    .clamp(2.3, 14.)
}
pub(super) fn settle_bank(
    s: &Surface,
    h: &mut [f32],
    tick: u32,
    exposed: [bool; 2],
    ps: &mut Vec<Puff>,
    rng: &mut Rng,
) {
    relax(h);
    let rate = if s.key == 0 { 0.014 } else { 0.004 };
    let mut left = 0.;
    for i in 0..h.len().saturating_sub(1) {
        let right = (h[i + 1] - h[i]) * rate;
        h[i] += right - left;
        left = right;
    }
    if let Some(last) = h.last_mut() {
        *last -= left;
    }
    if s.key == 0 && tick % 60 == 0 {
        for v in h.iter_mut() {
            *v -= (*v - 11.).max(0.) * 0.06;
        }
    }
    if s.key == 0 || h.len() < 4 {
        return;
    }
    // Slowly compact excess powder without immediately erasing a fresh mound.
    if tick % 60 == 0 {
        for (i, v) in h.iter_mut().enumerate() {
            if *v > 2.3 {
                *v -= (*v - capacity(i, s.key)).max(0.) * 0.065;
            }
        }
    }
    if tick % 24 != 0 || ps.len() > 530 {
        return;
    }
    for right in [false, true] {
        if !exposed[usize::from(right)] {
            continue;
        }
        let k = if right { h.len() - 1 } else { 0 };
        let sign = if right { 1. } else { -1. };
        let edge = if right { s.r } else { s.l };
        if h[k] < 2.8 || rng.f() > ((h[k] - 2.) * 0.048).min(0.38) {
            continue;
        }
        let count = 2 + (rng.f() * 4.) as usize;
        let y = s.y - h[k] * 0.45;
        h[k] = (h[k] - count as f32 * 0.22).max(0.);
        for _ in 0..count {
            ps.push(Puff {
                size: 0.8 + 1.15 * rng.f(),
                x: edge + sign * (0.1 + rng.f()),
                y: y + rng.f() * 2.,
                vx: sign * (0.18 + 0.8 * rng.f()),
                vy: 0.15 + 0.82 * rng.f(),
                life: 22 + (rng.f() * 15.) as u8,
            });
        }
    }
}
pub(super) fn depth(s: &Surface, h: &[f32], x: f32) -> f32 {
    if h.is_empty() || x < s.l || x >= s.r {
        return 0.0;
    }
    let p = (x - s.l) / STEP;
    let c = p as usize;
    let at = |i: usize| h[i.min(h.len() - 1)];
    let d = (x - s.l).min(s.r - x).max(0.);
    let edge = if s.key == 0 {
        1.
    } else {
        0.51 + 0.49 * ease(d / 13.)
    };
    edge * smooth(
        at(c.saturating_sub(1)),
        at(c),
        at(c + 1),
        at(c + 2),
        p.fract(),
    )
    .min(if s.key == 0 {
        MAXH
    } else {
        s.y.max(0.).min(MAXH)
    })
}

pub(super) fn deposit(h: &mut [f32], c: usize, amount: f32) {
    if h.is_empty() {
        return;
    }
    // A visible flake represents a small patch of powder. Preserve mass at the edges.
    let last = h.len() - 1;
    for (i, weight) in [1.0, 4.0, 6.0, 4.0, 1.0].into_iter().enumerate() {
        let k = (c + i).saturating_sub(2).min(last);
        h[k] = (h[k] + amount * weight / 16.0).min(MAXH);
    }
}

pub(super) fn grow(r: f32, eaten: f32) -> f32 {
    (r * r + eaten * PACK / std::f32::consts::PI)
        .sqrt()
        .min(MAXR)
}

// The rolling contact patch sweeps out an area, measured in pixels squared.
// Never harvest more powder than fits on the sphere, even on repeated passes.
pub(super) fn collect_snow(b: &mut Ball, s: &Surface, h: &mut [f32], distance: f32) {
    if distance < 0.001 || b.r >= MAXR || b.x < s.l || b.x >= s.r {
        return;
    }
    let mut capacity = (MAXR * MAXR - b.r * b.r) * std::f32::consts::PI / PACK;
    let mut area = 0.0;
    let patch = (b.r * 0.62).max(STEP * 1.5);
    let i = ((b.x - s.l) / STEP) as usize;
    let n = (patch / STEP).ceil() as usize + 1;
    for k in i.saturating_sub(n)..(i + n + 1).min(h.len()) {
        let d = ((s.l + k as f32 * STEP - b.x) / patch).abs();
        let take =
            (h[k] - 0.18).max(0.0) * (1.0 - (-1.16 * distance * (1.0 - d).max(0.0) / patch).exp());
        let a = (take * STEP).min(capacity);
        h[k] -= a / STEP;
        area += a;
        capacity -= a;
    }
    b.r = grow(b.r, area);
}

pub(super) fn seed(s: &Surface, h: &mut [f32], x: f32, id: u32) -> Option<Ball> {
    let c = ((x - s.l) / STEP) as usize;
    let range = c.saturating_sub(6)..(c + 7).min(h.len());
    let available = range.clone().map(|k| h[k] * STEP).sum::<f32>();
    let area = SEED * SEED * std::f32::consts::PI / PACK;
    if available < area * 0.28 {
        return None;
    }
    let fraction = (area / available).min(0.91);
    for k in range {
        h[k] *= 1.0 - fraction;
    }
    let r = grow(0.0, available * fraction);
    Some(Ball {
        id,
        x,
        y: s.y - depth(s, h, x) - r,
        r,
        on: s.key,
        style: 0,
        ..Ball::default()
    })
}

// Keep the contact point close to the pointer even at high input speeds.
// Store travel separately so a fast sweep does not launch a ballistic projectile.
pub(super) fn drive(b: &mut Ball, mx: f32) {
    let travel = mx - b.x;
    b.guided = Some(travel);
    let requested = (travel / DT).clamp(-14.0, 14.0);
    b.vx += (requested - b.vx) * 0.56;
}
pub(super) fn gather_path(b: &mut Ball, s: &Surface, h: &mut [f32], from: f32) {
    let end = b.x;
    let d = end - from;
    let n = (d.abs() / 2.0).ceil().max(1.0) as usize;
    for i in 0..n {
        b.x = from + d * (i as f32 + 0.5) / n as f32;
        collect_snow(b, s, h, d.abs() / n as f32);
    }
    b.x = end;
}
pub(super) fn brake(v: f32, slope: f32, powder: f32, r: f32) -> f32 {
    let v = v + DT * 0.74 * slope / (1.0 + slope * slope);
    let drag = 0.065 + 0.009 * powder.min(12.0) + v.abs() * 0.019;
    v.signum() * (v.abs() - DT * drag * (11.0 / r).sqrt()).max(0.0)
}

pub(super) fn gaze(b: &mut Ball, mx: f32, my: f32) {
    let (dx, dy) = (mx - b.x, b.y - my);
    let scale = (dx * dx + dy * dy + (b.r * 1.4).powi(2)).sqrt();
    let follow = ease(dy / (b.r * 0.43));
    let k = 1.0 - (-18.0 / HZ).exp();
    b.look_x += (follow * dx / scale - b.look_x) * k;
    b.look_y += (follow * dy / scale - b.look_y) * k;
}

// Branch contacts share their coordinates with the visible snow ridges.
pub(super) fn branch(i: usize) -> (f32, f32, f32, f32) {
    let (x, y, span) = [
        (0., 130., 6.),
        (2., 117., 7.),
        (6., 108., 7.),
        (8., 99., 11.),
        (13., 87., 11.),
        (17., 75., 12.),
        (20., 62., 13.),
        (25., 49., 14.),
        (30., 36., 16.),
        (34., 19., 16.),
    ][i / 2];
    let sign = if i % 2 == 0 { -1. } else { 1. };
    (
        sign * x,
        y + if i % 2 == 0 { 0. } else { -0.55 },
        sign,
        span,
    )
}
pub(super) fn branch_height(i: usize, q: f32) -> Option<f32> {
    let (offset, up, side, len) = branch(i);
    let x = offset + len * q * side;
    let u = up - 1.85 * q + 0.47 * ((i as f32) * 1.7 + q * 9.).sin() * q;
    (0..15)
        .map(|j| u - j as f32 * 0.45)
        .find(|&a| art::fir_hit(x, a))
}
pub(super) fn tree_half(up: f32) -> f32 {
    if !(0.0..=TREE_H).contains(&up) {
        return 0.;
    }
    if up < 8. {
        return 3.0;
    }
    (0..10)
        .map(|k| branch(k * 2 + 1))
        .filter(|(_, y, _, _)| *y + 2. >= up && *y - 15. <= up)
        .map(|(x, y, _, span)| x + span - ((y - up) * 0.21).abs())
        .fold(3., f32::max)
}
#[derive(Default)]
pub(super) struct Tree {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub covers: Vec<Rect>,
    pub scale: f32,
    pub bend: f32,
    pub speed: f32,
    pub load: [f32; 20],
    pub grab: Option<(f32, f32)>,
}
impl Tree {
    pub fn size(&self) -> f32 {
        if self.scale > 0.0 {
            self.scale
        } else {
            1.0
        }
    }
    pub fn axis(&self, up: f32) -> f32 {
        self.x + self.bend * (up / TREE_H).powi(2)
    }
    pub fn hit(&self, x: f32, y: f32) -> bool {
        if self.covers.iter().any(|r| in_rect(r, x, y)) {
            return false;
        }
        let u = (self.y - y) / self.size();
        art::fir_hit((x - self.axis(u)) / self.size(), u)
    }
    fn catch(&mut self, x: f32, y: f32, old: f32) -> bool {
        let z = self.size();
        if (x - self.x).abs() > 56.0 * z || self.y - y > TREE_H * z || y > self.y {
            return false;
        }
        if self.covers.iter().any(|r| in_rect(r, x, y)) {
            return false;
        }
        for i in 0..self.load.len() {
            let (x0, u, side, len) = branch(i);
            let q = (((x - self.axis(u)) / z - x0) * side / len).clamp(0., 1.);
            let d = ((x - self.axis(u)) / z - x0) * side;
            if d < -0.7 || d > len + 0.7 {
                continue;
            }
            if (self.y - y - u * z).abs() > 12. * z {
                continue;
            }
            let Some(at) = branch_height(i, q) else {
                continue;
            };
            let top = self.y - (at + self.load[i] * 1.45) * z;
            if old <= top && y >= top && self.load[i] < 0.96 {
                self.load[i] = (self.load[i] + 0.18).min(1.);
                return true;
            }
        }
        false
    }
    pub fn step(&mut self, mx: f32, my: f32, floor: f32, sw: f32, wind: f32) {
        let edge = (52.0 * self.size()).min(sw * 0.5);
        let prev = self.vx;
        if let Some((ox, oy)) = self.grab {
            let x = (mx + ox).clamp(edge, sw - edge);
            let y = (my + oy).clamp((TREE_H * self.size()).min(floor), floor);
            self.vx += ((x - self.x) / DT - self.vx) * 0.27;
            self.vy += ((y - self.y) / DT - self.vy) * 0.27;
            self.vx = self.vx.clamp(-12.0, 12.0);
            self.vy = self.vy.clamp(-14.0, 14.0);
            self.x = x;
            self.y = y;
        } else {
            self.vy = (self.vy + 0.93 * DT).min(25.0);
            self.x += self.vx * DT;
            self.y += self.vy * DT;
            if self.x < edge || self.x > sw - edge {
                self.x = self.x.clamp(edge, sw - edge);
                self.vx *= -0.21;
            }
            if self.y >= floor {
                self.y = floor;
                if self.vy > 4.0 {
                    self.speed += 0.33 * self.vy;
                    self.vy *= -0.13;
                } else {
                    self.vy = 0.0;
                }
                self.vx = self.vx.signum() * (self.vx.abs() - DT * 0.81).max(0.0);
            }
        }
        self.speed +=
            DT * (0.38 * wind - 0.118 * self.bend - 0.26 * self.speed) - (self.vx - prev) * 0.46;
        self.speed = self.speed.clamp(-10.0, 10.0);
        self.bend = (self.bend + DT * self.speed).clamp(-20.0, 20.0);
    }
    pub fn impact(&mut self, b: &mut Ball, held: bool) -> bool {
        let z = self.size();
        let up = self.y - b.y;
        if up < -b.r || up > TREE_H * z + b.r || (b.x - self.x).abs() > 65.0 * z + b.r {
            return false;
        }
        if self.covers.iter().any(|r| in_rect(r, b.x, b.y)) {
            return false;
        }
        // Sample the outline across the ball's vertical extent, including branch tips.
        let side = if b.x < self.axis(up / z) { -1.0 } else { 1.0 };
        let mut overlap = 0.0f32;
        let mut contact = 0.0;
        for k in -10..=10 {
            let dy = b.r * k as f32 * 0.1;
            let u = (up + dy) / z;
            let half = tree_half(u) * z;
            if half <= 0.0 {
                continue;
            }
            let pen = half + (b.r * b.r - dy * dy).max(0.0).sqrt() - (b.x - self.axis(u)) * side;
            if pen > overlap {
                overlap = pen;
                contact = u;
            }
        }
        if overlap <= 0.0 {
            return false;
        }
        let closing = ((self.vx - b.vx) * side).max(0.0);
        let impulse = closing + 0.28 * (b.vy - self.vy).max(0.0);
        let mass = (b.r / 14.0).powi(2);
        if self.grab.is_none() {
            self.vx = (self.vx - side * impulse * mass * 0.12).clamp(-10.0, 10.0);
        }
        self.speed -= side * impulse * mass * 0.52 * (0.23 + contact / TREE_H);
        if !held {
            b.x += side * overlap;
            b.vx += side * closing * 1.19;
            if b.vy > 2.0 {
                b.vy *= 0.62;
            }
        }
        !held && impulse > 12.0
    }
    pub fn shed(&mut self, puffs: &mut Vec<Puff>, rng: &mut Rng) {
        let shaken = self.speed.abs() > 2.1;
        if !shaken && rng.f() > 0.018 {
            return;
        }
        for i in 0..self.load.len() {
            let load = self.load[i];
            if load < 0.08 || (!shaken && load < 0.52) {
                continue;
            }
            let (x0, up, side, len) = branch(i);
            let x = self.axis(up) + (x0 + side * len * 0.86) * self.size();
            let y = self.y - (up - 1.8) * self.size();
            if self.covers.iter().any(|r| in_rect(r, x, y)) {
                continue;
            }
            let loss = if shaken { load } else { 0.28 };
            for _ in 0..(loss * 7.).ceil() as usize {
                puffs.push(Puff {
                    size: 0.64 + rng.f() * 1.18,
                    x: x + rng.f() * 3. - 1.5,
                    y,
                    vx: side * (0.22 + rng.f() * 0.7) + self.vx * 0.18,
                    vy: 0.12 + rng.f() * 0.9,
                    life: 25,
                });
            }
            self.load[i] -= loss;
            if !shaken {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn floor() -> Surface {
        Surface {
            key: 0,
            l: 0.0,
            r: 1920.0,
            y: 1032.0,
            bottom: 1032.0,
        }
    }
    #[test]
    fn framerate_and_stall() {
        for fps in [30, 60, 90, 120, 144, 165, 240] {
            let mut c = Clock::default();
            let steps: usize = (0..fps * 10).map(|_| c.steps(1.0 / fps as f64)).sum();
            assert_eq!(steps, 1200);
            assert!(c.steps(60.0) <= 9);
        }
    }
    #[test]
    fn no_initial_blanket_and_gradual_accumulation() {
        let ground = [floor()];
        let mut piles = HashMap::from([(0, vec![0.0; len_of(&ground[0])])]);
        let mut w = Weather::default();
        let mut rng = Rng(12345);
        assert!(w.flakes.is_empty());
        for i in 1..=120 * 120 {
            w.advance(0.4, 0.25, 1920.0, 1080.0, &mut rng);
            w.settle(&ground, &mut piles, &mut rng, 1032.0, None);
            if i % 6 == 0 {
                relax(piles.get_mut(&0).unwrap());
            }
            if i == 120 {
                assert!((1..=3).contains(&w.flakes.len()));
                assert!(w.flakes.iter().all(|f| f.y < 95.0));
            }
            if i == 120 * 9 {
                assert!(piles[&0].iter().all(|&v| v == 0.0));
            }
            if i % 1200 == 0 {
                let avg = piles[&0].iter().sum::<f32>() / piles[&0].len() as f32;
                println!(
                    "{} s, {} flakes, mean {:.2} px",
                    i / 120,
                    w.flakes.len(),
                    avg
                );
            }
        }
        assert!(piles[&0].iter().all(|&v| (0.0..=MAXH).contains(&v)));
        assert!(piles[&0].iter().sum::<f32>() > 1500.0);
        for _ in 0..120 * 30 {
            w.advance(0.0, 0.0, 1920.0, 1080.0, &mut rng);
            w.settle(&ground, &mut piles, &mut rng, 1032.0, None);
        }
        assert!(w.flakes.is_empty());
    }
    #[test]
    fn rolling_conserves_packed_area() {
        let s = floor();
        let mut h = vec![6.0; len_of(&s)];
        let mut b = seed(&s, &mut h, 200.0, 1).unwrap();
        let mass = |r: f32| r * r * std::f32::consts::PI / PACK;
        let initial = 6.0 * h.len() as f32 * STEP;
        let start = b.r;
        for _ in 0..700 {
            b.x += 0.8;
            collect_snow(&mut b, &s, &mut h, 0.8);
        }
        assert!(b.r > start && b.r <= MAXR);
        assert!(h[80] < 5.0);
        assert!((mass(b.r) + h.iter().sum::<f32>() * STEP - initial).abs() < 0.2);
        let mut full = Ball {
            r: MAXR,
            x: 800.0,
            ..Default::default()
        };
        let before = h.clone();
        collect_snow(&mut full, &s, &mut h, 2.0);
        collect_snow(&mut b, &s, &mut h, 0.0);
        assert_eq!(h, before);
        h.fill(0.0);
        assert!(seed(&s, &mut h, 200.0, 2).is_none());
    }
    #[test]
    fn rolling_friction_and_slope() {
        assert!(brake(4.0, 0.0, 9.0, 10.0) < brake(4.0, 0.0, 0.0, 10.0));
        assert!(brake(0.0, 0.4, 0.0, 10.0) > 0.0);
        assert_eq!(brake(0.0, 0.0, 5.0, 10.0), 0.0);
        let mut b = Ball {
            r: 9.0,
            ..Default::default()
        };
        drive(&mut b, 0.4);
        assert!(b.vx > 0.0 && b.vx < 1.0);
        for _ in 0..200 {
            b.vx = brake(b.vx, 0.0, 3.0, b.r);
        }
        assert_eq!(b.vx, 0.0);
    }
    #[test]
    fn eyes_reset_below_head() {
        let mut b = Ball {
            x: 200.0,
            y: 200.0,
            r: 12.0,
            ..Default::default()
        };
        for _ in 0..100 {
            gaze(&mut b, 500.0, 20.0);
        }
        assert!(b.look_x > 0.5 && b.look_y > 0.2);
        for _ in 0..100 {
            gaze(&mut b, 0.0, 110.0);
        }
        assert!(b.look_x < -0.45);
        for _ in 0..100 {
            gaze(&mut b, 600.0, 201.0);
        }
        assert!(b.look_x.abs() + b.look_y.abs() < 0.001);
    }
    #[test]
    fn tree_lands_and_stops() {
        let mut tree = Tree {
            x: 300.0,
            y: 450.0,
            vx: 5.0,
            bend: 12.0,
            ..Default::default()
        };
        for _ in 0..600 {
            tree.step(0.0, 0.0, 800.0, 1280.0, 0.0);
        }
        assert_eq!(tree.y, 800.0);
        assert_eq!(tree.vx, 0.0);
        assert!(tree.bend.abs() < 0.01);
        assert!(tree.hit(tree.x, 750.0));
        assert!(!tree.hit(tree.x - 80.0, 750.0));
    }
    #[test]
    fn impact_moves_tree_and_rebounds() {
        let mut tree = Tree {
            x: 300.0,
            y: 600.0,
            ..Default::default()
        };
        let mut b = Ball {
            x: 257.0,
            y: 580.0,
            vx: 7.0,
            r: 12.0,
            ..Default::default()
        };
        assert!(!tree.impact(&mut b, false));
        assert!(b.vx < 0.0 && tree.vx > 0.0 && tree.speed > 0.0);
        assert!(tree.catch(300.0, 470.0, 469.0));
        assert!(tree.load.iter().sum::<f32>() > 0.0);
        tree.speed = 3.0;
        let mut p = Vec::new();
        tree.shed(&mut p, &mut Rng(123));
        assert!(!p.is_empty());
    }
}

// Continuous contact tracking avoids a false ball when the pointer crosses a
// thin ledge vertically. A long sweep and rubbing in place both work.
#[derive(Default)]
pub(super) struct Sweep {
    key: Option<usize>,
    travel: f32,
    idle: u32,
    pub pressed: bool,
    pub still: u8,
}
impl Sweep {
    // Mouse polling can produce zero-delta samples between real movements.
    // Keep ownership across those samples, then let the ball coast.
    pub fn steer(&mut self, b: &mut Ball, mx: f32, my: f32, dx: f32, sw: f32) -> bool {
        if b.on == AIR
            || b.level != 0
            || b.top
            || (mx - b.x).abs() > 0.45 * sw
            || (my - b.y).abs() > b.r + 31.0
        {
            self.still = 0;
            return false;
        }
        if dx.abs() < 0.025 && !self.pressed {
            self.still = self.still.saturating_add(1);
            if self.still >= 10 {
                self.still = 0;
                return false;
            }
            b.guided = Some(0.);
        } else {
            self.still = 0;
            drive(b, mx);
        }
        true
    }
    pub fn update(&mut self, key: Option<usize>, dx: f32, dy: f32) -> bool {
        if key != self.key || dx.abs() > 80.0 || dy.abs() > 12.0 {
            self.travel = 0.0;
            self.key = key;
            self.idle = 0;
            return false;
        }
        if key.is_none() || dx.abs() < 0.05 || dx.abs() < dy.abs() * 1.3 {
            self.idle = self.idle.saturating_add(1);
            if self.idle > 14 {
                self.travel = 0.0;
            }
            return false;
        }
        self.idle = 0;
        self.travel += dx.abs();
        let ready = self.travel >= if self.pressed { 14.0 } else { 34.0 };
        if ready {
            self.travel = 0.0;
        }
        ready
    }
}
pub(super) fn powder_spray(
    ps: &mut Vec<Puff>,
    rng: &mut Rng,
    x: f32,
    y: f32,
    speed: f32,
    distance: f32,
) {
    if distance <= 0.01 || ps.len() >= 590 {
        return;
    }
    let amount = distance * 0.18;
    for _ in 0..(amount + rng.f()).min(6.0) as u32 {
        ps.push(Puff {
            size: 0.65 + 1.12 * rng.f(),
            x: x + rng.f() * 4.0 - 2.0,
            y: y - 0.5,
            vx: speed.clamp(-10.0, 10.0) * (0.09 + rng.f() * 0.21) + rng.f() * 1.5 - 0.75,
            vy: -0.7 - rng.f() * 2.9,
            life: 10 + (rng.f() * 11.0) as u8,
        });
    }
}
// Resolve releases close to the top of a mound before throwing. Only a
// controlled drop can snap in, so fast side hits still produce a spray.
pub(super) fn socket(a: &Ball, b: &Ball) -> bool {
    let r = a.r + b.r;
    b.on != AIR
        && !b.top
        && (a.x - b.x).abs() <= r * 0.71 + 2.0
        && (b.y - a.y) >= 0.34 * r
        && (b.y - a.y) <= r + 20.0
        && ((a.x - b.x).abs() <= r * 0.56
            && b.y - a.y >= 0.59 * r
            && (a.vy - b.vy).abs() < FALL_BREAK * 0.75
            || !hit_breaks(a.vx - b.vx, a.vy - b.vy))
}
pub(super) fn move_held(
    b: &mut Ball,
    cursor: (f32, f32),
    offset: (f32, f32),
    speed: (f32, f32),
    sw: f32,
    floor: f32,
) {
    b.x = (cursor.0 + offset.0).clamp(b.r, sw - b.r);
    b.y = (cursor.1 + offset.1).clamp(b.r, floor - b.r);
    b.vx = speed.0.clamp(-22., 22.);
    b.vy = speed.1.clamp(-22., 22.);
    b.on = AIR;
}
pub(super) fn release(balls: &mut [Ball], held: &[(u32, f32, f32)]) {
    if held.len() > 1 {
        for b in balls
            .iter_mut()
            .filter(|b| held.iter().any(|p| p.0 == b.id))
        {
            b.vx = 0.0;
            b.vy = 0.0;
            b.carried = 18;
        }
    }
    if held.len() != 1 {
        return;
    }
    let Some(i) = balls.iter().position(|p| p.id == held[0].0) else {
        return;
    };
    let a = balls[i];
    if let Some(target) = balls
        .iter()
        .filter(|p| {
            p.id != a.id
                && (socket(&a, p)
                    || (p.on != AIR
                        && !p.top
                        && (p.x - a.x).abs() < 0.76 * (a.r + p.r)
                        && (p.y - a.y) > 0.27 * (a.r + p.r)
                        && (p.y - a.y) < a.r + p.r + 16.))
        })
        .min_by(|b, c| (b.x - a.x).abs().total_cmp(&(c.x - a.x).abs()))
        .copied()
    {
        balls[i].join = 1;
        balls[i].lift = (a.y - (target.y - (target.r + a.r) * 0.82)).min(-3.0);
        balls[i].slide = (a.x - target.x) * 0.90;
        balls[i].x = target.x + (a.x - target.x) * 0.10;
        balls[i].y = target.y - (target.r + a.r) * 0.82;
        balls[i].vx = 0.0;
        balls[i].vy = 0.0;
        balls[i].under = target.id;
    }
}
// Normal velocity does the crushing, tangential motion may skim past.
pub(super) fn impact_breaks(a: &Ball, b: &Ball) -> bool {
    let (x, y) = (a.x - b.x, a.y - b.y);
    let r = a.r + b.r;
    let d2 = x * x + y * y;
    if d2 > r * r || a.under == b.id || b.under == a.id {
        return false;
    }
    let (vx, vy) = (a.vx - b.vx, a.vy - b.vy);
    let d = d2.sqrt();
    let closing = if d > 0.01 {
        -(x * vx + y * vy) / d
    } else {
        (vx * vx + vy * vy).sqrt()
    };
    closing > HIT_BREAK + 4.25 * y.abs() / d.max(0.01)
}

#[cfg(test)]
mod interaction_tests {
    use super::*;
    fn ball(id: u32, x: f32, y: f32) -> Ball {
        Ball {
            id,
            x,
            y,
            r: 14.0,
            ..Default::default()
        }
    }
    #[test]
    fn one_sweep_can_roll_but_diagonal_crossing_cannot() {
        let mut s = Sweep::default();
        for _ in 0..40 {
            assert!(!s.update(Some(42), 2.0, 6.0));
        }
        assert!((0..20).any(|_| s.update(Some(42), 2.0, 0.0)));
        assert!(!s.update(None, 20.0, 0.0));
        assert!(!s.update(Some(43), 20.0, 0.0));
    }
    #[test]
    fn gentle_release_centres_in_upper_socket() {
        let mut balls = [ball(1, 200.0, 350.0), ball(2, 210.0, 319.0)];
        release(&mut balls, &[(2, 0.0, 0.0)]);
        assert_eq!(balls[1].under, 1);
        assert!((balls[1].x - 200.0).abs() < 2.0);
        assert!(!impact_breaks(&balls[1], &balls[0]));
    }
    #[test]
    fn fast_hit_shatters_grazing_pass_does_not() {
        let a = ball(1, 90.0, 150.0);
        let mut b = ball(2, 115.0, 150.0);
        b.vx = -9.0;
        assert!(impact_breaks(&a, &b));
        b.vx = 9.0;
        assert!(!impact_breaks(&a, &b));
        b.vx = 0.0;
        b.vy = 15.0;
        assert!(!impact_breaks(&a, &b));
        b.x = 90.0;
        b.y = 124.0;
        assert!(impact_breaks(&a, &b));
        assert!(!socket(&b, &a));
    }
    #[test]
    fn independent_gaze() {
        let (mut a, mut b) = (ball(1, 10.0, 200.0), ball(2, 210.0, 200.0));
        for _ in 0..80 {
            gaze(&mut a, 110.0, 130.0);
            gaze(&mut b, 110.0, 130.0);
        }
        assert!(a.look_x > 0.6 && b.look_x < -0.6 && b.look_y > 0.4);
        for _ in 0..80 {
            gaze(&mut a, 800.0, 201.0);
            gaze(&mut b, 800.0, 201.0);
        }
        assert!(a.look_x.abs() < 0.001 && b.look_y.abs() < 0.001);
    }
}
#[derive(Default)]
pub(super) struct Gesture {
    latched: bool,
    away: u32,
}
impl Gesture {
    pub fn track(&mut self, edge: bool, held: bool) {
        if edge || held {
            self.away = 0;
        } else {
            self.away = self.away.saturating_add(1);
            if self.away >= 12 {
                self.latched = false;
            }
        }
    }
    pub fn ready(&self) -> bool {
        !self.latched
    }
    pub fn commit(&mut self) {
        self.latched = true;
        self.away = 0;
    }
}
pub(super) fn brush(
    s: &Surface,
    h: &mut [f32],
    x: f32,
    dx: f32,
    ps: &mut Vec<Puff>,
    rng: &mut Rng,
) {
    if dx.abs() < 0.08 || dx.abs() > 42.0 || x < s.l || x >= s.r {
        return;
    }
    let y = s.y - depth(s, h, x);
    let mut mass = 0.0;
    let c = ((x - s.l) / STEP) as usize;
    for i in c.saturating_sub(3)..(c + 4).min(h.len()) {
        let w = (1.0 - (s.l + i as f32 * STEP - x).abs() / 12.0).max(0.0);
        let loss = (h[i] * 0.009 * dx.abs() * w).min(h[i]);
        mass += loss * STEP;
        h[i] -= loss;
    }
    if mass > 0.0 {
        powder_spray(ps, rng, x, y, dx / DT, mass.min(10.0));
    }
}
pub(super) fn merge_mound(m: &Mound, s: &Surface, h: &mut [f32]) {
    for (i, v) in h.iter_mut().enumerate() {
        let d = (s.l + i as f32 * STEP - m.x) / m.half;
        if d.abs() < 1.0 {
            *v = v.max(m.height(s.l + i as f32 * STEP, 1.)).min(MAXH);
        }
    }
}
pub(super) fn detach(b: &mut Ball) {
    b.under = 0;
    b.level = 0;
    b.top = false;
    b.join = 0;
    b.on = AIR;
}
pub(super) fn transform(b: &Ball) -> Ball {
    let mut out = *b;
    if b.join != 0 && b.join < 42 {
        let t = (b.join - 1) as f32 / 41.0;
        let landing = (t / 0.63).min(1.0);
        out.x += b.slide * (1.0 - ease(t / 0.8));
        // Accelerate into contact, compress slightly and settle on a small rebound.
        let spring = ((t - 0.63) / 0.37).max(0.0);
        out.y += b.lift * (1.0 - landing * landing)
            + 1.3 * (spring * std::f32::consts::TAU).sin() * (1.0 - spring);
        out.r *= 1.0 + 0.045 * (spring * std::f32::consts::PI).sin();
    }
    out
}
