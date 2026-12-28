use super::*;

// Keep horizontal slices of the original bank together for the first few frames.
pub(super) struct Slip {
    pub x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    half: f32,
    h: f32,
    pub age: f32,
}
pub(super) fn remove_sill(
    surf: &[Surface],
    idx: usize,
    heaps: &mut HashMap<usize, Vec<f32>>,
    out: &mut Vec<Slip>,
    rng: &mut Rng,
    hi: f32,
    enabled: bool,
) {
    let s = &surf[idx];
    let Some(h) = heaps.remove(&s.key) else {
        return;
    };
    if !enabled || s.y <= 0. {
        return;
    }
    let lo = 0.;
    let mut x = s.l.max(lo);
    let end = s.r.min(hi);
    while x < end {
        let width = (5. + rng.f() * 9.).min(end - x);
        let mid = x + width * 0.5;
        let v = depth(s, &h, mid).min(s.y.max(0.));
        if v > 0.18 && visible(surf, idx, mid) {
            out.push(Slip {
                x: mid,
                y: s.y - v * 0.5,
                vx: rng.f() * 34. - 17.,
                vy: 18. + rng.f() * 52.,
                half: width * 0.5,
                h: v,
                age: 0.,
            });
        }
        x += width;
    }
    out.drain(..out.len().saturating_sub(850));
}
impl Slip {
    pub fn step(&mut self, floor: f32) -> bool {
        self.age += 1. / HZ;
        self.vy = (self.vy + 1390. / HZ).min(1150.);
        self.y += self.vy / HZ;
        self.x += self.vx / HZ;
        self.y < floor && self.age < 1.6
    }
    pub fn draw(&self, cv: &mut Canvas, floor: f32) {
        let f = ease(self.age * 2.);
        let a = (1. - ease((self.age - 0.65) / 0.95)) * ease((floor - self.y) / 14.);
        if a < 0.01 {
            return;
        }
        let w = self.half * (1. - 0.63 * f);
        cv.mark(
            self.x - w - 4.,
            self.y - self.h - 9.,
            self.x + w + 4.,
            self.y + self.h + 9.,
        );
        for i in -1..=1 {
            let u = i as f32;
            let r = (self.h * 0.42 + 0.48).min(self.half * 0.64 + 0.5) * (1. - 0.48 * f);
            cv.disc(
                self.x + u * w * 0.72,
                self.y + f * u * (self.vx * 0.33),
                r,
                0xf1f4f6,
                a,
            );
        }
    }
}
pub(super) fn landing(ps: &mut Vec<Puff>, rng: &mut Rng, x: f32, y: f32, r: f32, speed: f32) {
    let k = (speed / 14.).clamp(0.15, 1.);
    for sign in [-1., 1.] {
        for _ in 0..(2. + k * 4.) as usize {
            ps.push(Puff {
                x: x + sign * r * (0.38 + 0.49 * rng.f()),
                y: y - 1.6,
                vx: sign * (0.64 + rng.f() * 1.7) * k.sqrt(),
                vy: -(0.18 + rng.f() * 0.86) * k,
                life: 8 + (rng.f() * 6.) as u8,
                size: 0.58 + 0.62 * rng.f(),
            });
        }
    }
}
// Displace only the loose top layer. Repeated contact must never dig a
// transparent trench through the packed snow under the lowest branches.
pub(super) fn pack_base(t: &Tree, floor: f32, h: &mut [f32], ps: &mut Vec<Puff>, rng: &mut Rng) {
    if floor - t.y > 1. || h.is_empty() {
        return;
    }
    let width = 11. * t.size() + 4.;
    let start = ((t.x - 2. * width) / STEP).max(0.) as usize;
    let end = (((t.x + 2. * width) / STEP).ceil() as usize + 1).min(h.len());
    let mut mass = 0.;
    for (i, height) in h.iter_mut().enumerate().take(end).skip(start) {
        let d = (i as f32 * STEP - t.x).abs() / width;
        if d < 1. {
            let limit = 8. + (MAXH - 8.) * ease(d);
            let kept = height.min(limit);
            mass += *height - kept;
            *height = kept;
        }
    }
    if mass > 1.5 {
        landing(ps, rng, t.x, floor - 1., width, 10.);
    }
    if mass == 0. {
        return;
    }
    let shoulder =
        |i: usize| (1. - (((i as f32 * STEP - t.x).abs() / width - 1.47) / 0.45).abs()).max(0.);
    let norm = (start..end).map(shoulder).sum::<f32>().max(1.);
    for (i, height) in h.iter_mut().enumerate().take(end).skip(start) {
        *height = (*height + mass * shoulder(i) / norm).min(14f32.max(*height));
    }
}
// Apply the same support constraint on the last button-up sample and during drag.
pub(super) fn floor_contact(balls: &mut [Ball], held: &[(u32, f32, f32)], floor: f32, h: &[f32]) {
    if held.is_empty() {
        return;
    }
    let s = Surface {
        key: 0,
        l: 0.,
        r: h.len() as f32 * STEP,
        y: floor,
        bottom: floor,
    };
    let mut lift = 0f32;
    for b in balls.iter().filter(|b| held.iter().any(|g| g.0 == b.id)) {
        lift = lift.max(b.y + b.r + depth(&s, h, b.x) - floor);
    }
    if lift > 0. {
        for b in balls
            .iter_mut()
            .filter(|b| held.iter().any(|g| g.0 == b.id))
        {
            b.y -= lift;
            b.vy = b.vy.min(0.);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimize_drops_snow_once_and_expires() {
        let s = [Surface {
            key: 7,
            l: 55.,
            r: 765.,
            y: 130.,
            bottom: 450.,
        }];
        let mut heaps = HashMap::from([(7, vec![7.; len_of(&s[0])])]);
        let mut slips = vec![];
        let mut rng = Rng(519);
        remove_sill(&s, 0, &mut heaps, &mut slips, &mut rng, 800., true);
        assert!(heaps.is_empty() && slips.len() > 30);
        let n = slips.len();
        remove_sill(&s, 0, &mut heaps, &mut slips, &mut rng, 800., true);
        assert_eq!(slips.len(), n);
        let y = slips[0].y;
        for _ in 0..24 {
            slips.retain_mut(|s| s.step(600.));
        }
        assert!(slips[0].y > y + 20. && slips[0].y < y + 60.);
        for _ in 0..200 {
            slips.retain_mut(|s| s.step(600.));
        }
        assert!(slips.is_empty());
    }
    #[test]
    fn branches_accumulate_and_shed_without_shaking() {
        let mut t = Tree {
            x: 210.,
            y: 580.,
            scale: 1.65,
            ..Default::default()
        };
        let mut w = Weather::default();
        let mut rng = Rng(517);
        let mut ps = vec![];
        let mut heaps = HashMap::new();
        for _ in 0..120 * 60 {
            w.advance(1., 0.2, 500., 600., &mut rng);
            w.settle(&[], &mut heaps, &mut rng, 600., Some(&mut t));
            t.shed(&mut ps, &mut rng);
        }
        assert!(t.load.iter().filter(|&&a| a > 0.).count() > 5);
        assert!(ps.iter().any(|p| p.vy > 0.));
    }
}
