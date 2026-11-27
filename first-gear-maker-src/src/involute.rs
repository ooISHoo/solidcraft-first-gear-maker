//! Tooth profile maths: involute flanks, the trochoid a rack cutter leaves at the root,
//! spherical involutes for bevel gears.
//!
//! A profile is described for half a pitch in polar form `(radius, theta)`, where `theta` is the
//! angle from the centre of a tooth SPACE towards the centre of the neighbouring tooth
//! (`0 ..= pi / z`). The other half is its mirror image.

use std::f64::consts::PI;

/// `(radius, theta)`.
pub type Polar = (f64, f64);

/// The involute function.
pub fn inv(a: f64) -> f64 {
    a.tan() - a
}

/// Radii of `n + 1` points on an involute of base radius `rb`, from `r0` to `r1`, evenly spaced
/// along the curve. Even spacing matters more than gathering points where the curve bends: a
/// fit-point spline through unevenly spaced points gets a near kink that SolidCraft's kernel
/// refuses when the face is later cut (doc/04-modeling-findings.md).
fn involute_radii(rb: f64, r0: f64, r1: f64, n: usize) -> Vec<f64> {
    // With roll angle t the radius is rb sqrt(1 + t^2) and the arc length rb t^2 / 2.
    let roll2 = |rad: f64| ((rad / rb).powi(2) - 1.0).max(0.0);
    let (a, b) = (roll2(r0), roll2(r1));
    (0..=n)
        .map(|k| match k {
            0 => r0,
            k if k == n => r1,
            k => rb * (1.0 + a + (b - a) * k as f64 / n as f64).sqrt(),
        })
        .collect()
}

/// `n + 1` points of a dense polyline, evenly spaced along it (its ends included).
fn spaced(dense: &[(f64, f64)], n: usize) -> Vec<(f64, f64)> {
    let mut len = vec![0.0; dense.len()];
    for i in 1..dense.len() {
        len[i] = len[i - 1] + (dense[i].0 - dense[i - 1].0).hypot(dense[i].1 - dense[i - 1].1);
    }
    let total = len[dense.len() - 1];
    let mut out = Vec::with_capacity(n + 1);
    let mut i = 0;
    for k in 0..=n {
        let target = total * k as f64 / n as f64;
        while i + 1 < dense.len() - 1 && len[i + 1] < target {
            i += 1;
        }
        let p = if k == 0 {
            dense[0]
        } else if k == n {
            dense[dense.len() - 1]
        } else {
            let span = len[i + 1] - len[i];
            let f = if span > 0.0 { ((target - len[i]) / span).clamp(0.0, 1.0) } else { 0.0 };
            (dense[i].0 + (dense[i + 1].0 - dense[i].0) * f, dense[i].1 + (dense[i + 1].1 - dense[i].1) * f)
        };
        if out.last().map_or(true, |q: &(f64, f64)| (q.0 - p.0).hypot(q.1 - p.1) > 1e-9) {
            out.push(p);
        }
    }
    out
}

/// One piece of a half profile, root towards tip. Consecutive pieces share their end point.
#[derive(Clone, Debug)]
pub enum Seg {
    /// A straight line between two points.
    Line(Polar, Polar),
    /// A smooth curve through the points.
    Fit(Vec<Polar>),
}

impl Seg {
    pub fn first(&self) -> Polar {
        match self {
            Seg::Line(a, _) => *a,
            Seg::Fit(p) => p[0],
        }
    }
    pub fn last(&self) -> Polar {
        match self {
            Seg::Line(_, b) => *b,
            Seg::Fit(p) => p[p.len() - 1],
        }
    }
}

/// Half a pitch of a gear outline: from the root circle (near the space centre) to the tip circle.
#[derive(Clone, Debug)]
pub struct HalfProfile {
    pub segs: Vec<Seg>,
}

impl HalfProfile {
    pub fn root(&self) -> Polar {
        self.segs[0].first()
    }
    pub fn tip(&self) -> Polar {
        self.segs[self.segs.len() - 1].last()
    }
    /// The half profile as a dense polyline, for area checks.
    pub fn polyline(&self) -> Vec<Polar> {
        let mut out = Vec::new();
        for s in &self.segs {
            match s {
                Seg::Line(a, b) => {
                    out.push(*a);
                    out.push(*b);
                }
                Seg::Fit(p) => out.extend_from_slice(p),
            }
        }
        out
    }
}

/// An external involute tooth cut by a standard rack cutter, in the transverse plane.
#[derive(Clone, Debug)]
pub struct Tooth {
    /// Module, mm.
    pub m: f64,
    pub z: u32,
    /// Pressure angle, radians.
    pub alpha: f64,
    /// Profile shift coefficient.
    pub x: f64,
    /// Addendum, dedendum and cutter tip radius, in modules.
    pub ha: f64,
    pub hf: f64,
    pub rho: f64,
    /// Circumferential backlash taken off the tooth thickness, mm.
    pub backlash: f64,
}

#[derive(Clone, Debug)]
pub struct Dims {
    /// Pitch, base, tip and root radii.
    pub r: f64,
    pub rb: f64,
    pub ra: f64,
    pub rf: f64,
    /// Tooth thickness on the pitch circle (arc).
    pub s: f64,
    pub undercut: bool,
    pub notes: Vec<String>,
}

/// Points used per curve. Fit-point splines through this many points follow the true curves to
/// well under a micron for ordinary modules.
pub const N_FILLET: usize = 8;
pub const N_FLANK: usize = 12;

impl Tooth {
    pub fn pitch_radius(&self) -> f64 {
        self.m * self.z as f64 / 2.0
    }

    /// The outline of an external gear: trochoid root fillet, then involute, per half pitch.
    /// `n_fillet` and `n_flank` are the number of spline intervals of each curve.
    pub fn profile(&self, n_fillet: usize, n_flank: usize) -> Result<(HalfProfile, Dims), String> {
        let (m, al) = (self.m, self.alpha);
        let z = self.z as f64;
        let r = self.pitch_radius();
        let rb = r * al.cos();
        let mut ra = r + m * (self.ha + self.x);
        let rf = r - m * (self.hf - self.x);
        let mut notes = Vec::new();
        if rf <= 0.05 * m {
            return Err("the root circle is too small (use more teeth or a smaller dedendum)".into());
        }
        let s = m * (PI / 2.0 + 2.0 * self.x * al.tan()) - self.backlash;
        if s <= 0.05 * m {
            return Err("no tooth thickness is left (the backlash or the negative profile shift is too large)".into());
        }
        let tau = 2.0 * PI / z;
        // Half the tooth's angle at a radius on the involute.
        let psi = |rad: f64| {
            let a = (rb / rad).min(1.0).acos();
            s / (2.0 * r) + inv(al) - inv(a)
        };
        // A pointed tooth: lower the tip circle until a small land is left.
        let land = |rad: f64| psi(rad) - 0.025 * m / rad;
        if land(ra) < 0.0 {
            let (mut lo, mut hi) = (rb.max(rf).max(r - 0.2 * m), ra);
            if land(lo) < 0.0 {
                return Err("the tooth tip is not possible (check the profile shift)".into());
            }
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if land(mid) >= 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            ra = lo;
            notes.push(format!("The teeth would come to a point, so the tip diameter was lowered to {:.3} mm", 2.0 * ra));
        }

        // The cutter: a rack whose tooth (which cuts the gear's tooth space) has half width `w0`
        // on its reference line and a tip rounded with radius `rho_f`.
        let w0 = PI * m / 4.0 + self.backlash / 2.0;
        let rho_max = (w0 - self.hf * m * al.tan()) / (1.0 / al.cos() - al.tan());
        if rho_max < 0.0 {
            return Err("there is no room for the root (the pressure angle or the dedendum is too large)".into());
        }
        let mut rho_f = self.rho * m;
        if rho_f > rho_max {
            rho_f = rho_max;
            notes.push(format!("The root fillet coefficient was limited to {:.3}", rho_f / m));
        }
        // Centre of the tip rounding: `uc` from the cutter tooth's centre line, `ec` below the
        // rolling line (towards the gear centre).
        let yc = self.hf * m - rho_f;
        let uc = (w0 - yc * al.tan() - rho_f / al.cos()).max(0.0);
        let ec = yc - self.x * m;
        if ec < 0.02 * m {
            return Err("the profile shift is too large (keep it below the dedendum coefficient minus the fillet coefficient)".into());
        }
        // The envelope of the rounding while the rack rolls: `ph` is the gear's turn.
        let ph0 = -uc / r;
        let ph1 = (ec / al.tan() - uc) / r;
        const DENSE: usize = 240;
        let mut dense: Vec<(f64, f64)> = Vec::with_capacity(DENSE + 1); // x, y; space centred on +Y
        for i in 0..=DENSE {
            let ph = ph0 + (ph1 - ph0) * i as f64 / DENSE as f64;
            let (dx, dy) = (uc + r * ph, ec);
            let d = dx.hypot(dy);
            let (qx, qy) = if d < 1e-12 { (uc, ec + rho_f) } else { (uc + rho_f * dx / d, ec + rho_f * dy / d) };
            let (bx, by) = (qx + r * ph, r - qy);
            dense.push((bx * ph.cos() - by * ph.sin(), bx * ph.sin() + by * ph.cos()));
        }
        let half_space = tau / 2.0;
        let th_inv = |rad: f64| half_space - psi(rad);
        // Where the fillet meets the involute: tangent at the fillet's end, or, with undercut,
        // where the trochoid crosses the involute.
        let mut join: Option<(usize, (f64, f64))> = None;
        let mut seen_outside = false;
        let mut prev: Option<(usize, f64)> = None;
        for (i, &(x, y)) in dense.iter().enumerate() {
            let rad = x.hypot(y);
            if rad <= rb * (1.0 + 1e-9) {
                prev = None;
                continue;
            }
            let g = x.atan2(y) - th_inv(rad);
            if g > 1e-12 {
                seen_outside = true;
            }
            if seen_outside && g <= 0.0 {
                if let Some((i0, g0)) = prev {
                    let t = g0 / (g0 - g);
                    let (x0, y0) = dense[i0];
                    join = Some((i0, (x0 + (x - x0) * t, y0 + (y - y0) * t)));
                    break;
                }
            }
            prev = Some((i, g));
        }
        let undercut = join.is_some();
        let fillet_xy: Vec<(f64, f64)> = match join {
            Some((i0, p)) => {
                let mut v = dense[..=i0].to_vec();
                v.push(p);
                v
            }
            None => dense,
        };
        let end = fillet_xy[fillet_xy.len() - 1];
        let rj = end.0.hypot(end.1).max(rb);
        if rj >= ra - 0.05 * m {
            return Err("the tooth profile is not possible (too few teeth; use a positive profile shift)".into());
        }
        let to_polar = |p: (f64, f64)| (p.0.hypot(p.1), p.0.atan2(p.1));
        let mut fillet: Vec<Polar> = spaced(&fillet_xy, n_fillet).into_iter().map(to_polar).collect();
        // The fillet starts on the root circle, on the space's side of its centre line.
        fillet[0] = (rf, fillet[0].1.max(0.0));
        let mut flank: Vec<Polar> = involute_radii(rb, rj, ra, n_flank).into_iter().map(|rad| (rad, th_inv(rad))).collect();
        flank[0] = fillet[fillet.len() - 1];
        if undercut {
            notes.push("The teeth are undercut (a positive profile shift avoids it)".into());
        }
        let mut segs = Vec::new();
        if fillet.len() >= 2 {
            segs.push(Seg::Fit(fillet));
        }
        segs.push(Seg::Fit(flank));
        Ok((HalfProfile { segs }, Dims { r, rb, ra, rf, s, undercut, notes }))
    }
}

/// The hole of an internal gear: its tooth spaces are the teeth of an external gear without a
/// root fillet. `space` is the width of a tooth space on the pitch circle. The "root" of the
/// returned half profile is the internal gear's tip circle (`r_tip`), its "tip" the internal
/// gear's root circle (`r_root`).
pub fn internal_profile(m: f64, z: u32, alpha: f64, space: f64, r_tip: f64, r_root: f64, n_flank: usize) -> Result<HalfProfile, String> {
    let r = m * z as f64 / 2.0;
    let rb = r * alpha.cos();
    let tau = 2.0 * PI / z as f64;
    let psi = |rad: f64| {
        let a = (rb / rad).min(1.0).acos();
        space / (2.0 * r) + inv(alpha) - inv(a)
    };
    if r_tip < rb {
        return Err("the tip circle of the internal gear is below its base circle".into());
    }
    if psi(r_root) * r_root < 0.02 * m {
        return Err("there is no room for the root of the internal gear (reduce the dedendum)".into());
    }
    if tau / 2.0 - psi(r_tip) < 0.02 * m / r_tip {
        return Err("no tooth is left on the internal gear (the backlash or the profile shift is too large)".into());
    }
    let flank: Vec<Polar> = involute_radii(rb, r_tip, r_root, n_flank).into_iter().map(|rad| (rad, tau / 2.0 - psi(rad))).collect();
    Ok(HalfProfile { segs: vec![Seg::Fit(flank)] })
}

/// A straight bevel gear's tooth, as cone angles from the gear's axis.
#[derive(Clone, Debug)]
pub struct BevelTooth {
    pub z: u32,
    /// Pitch, base, tip and root cone angles, radians.
    pub delta: f64,
    pub delta_b: f64,
    pub delta_a: f64,
    pub delta_f: f64,
    /// Half the tooth's angle about the axis on the pitch cone, radians.
    pub half_pitch_angle: f64,
}

impl BevelTooth {
    /// The spherical involute's angle about the axis at cone angle `dp`.
    fn phi(&self, dp: f64) -> f64 {
        let dp = dp.max(self.delta_b);
        let db = self.delta_b;
        (dp.cos() / db.cos()).min(1.0).acos() / db.sin() - (db.tan() / dp.tan()).min(1.0).acos()
    }
    fn psi(&self, dp: f64) -> f64 {
        self.half_pitch_angle + self.phi(self.delta) - self.phi(dp)
    }
    /// The section of the tooth cones by a plane square to the axis at distance 1 from the
    /// apex: radius `tan(cone angle)`. Scale it by the plane's real distance.
    pub fn unit_profile(&self, n_flank: usize) -> Result<HalfProfile, String> {
        let tau = 2.0 * PI / self.z as f64;
        let mut da = self.delta_a;
        if self.psi(da) < 0.02 * tau {
            let (mut lo, mut hi) = (self.delta, da);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if self.psi(mid) >= 0.02 * tau {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            da = lo;
        }
        // The involute's radius of curvature is zero on the base cone, which the kernel's checks
        // refuse as a cusp once the flank is cut by the blank: start the curve a little above it
        // and reach it with the straight radial flank.
        let d0 = self.delta_f.max(self.delta_b + 0.04 * (da - self.delta_b));
        let mut segs = Vec::new();
        let th0 = tau / 2.0 - self.psi(d0);
        if th0 <= 0.0 {
            return Err("there is no room for the root of the bevel gear (use more teeth)".into());
        }
        if self.delta_f < d0 {
            // Below the base cone there is no involute: a straight radial flank.
            segs.push(Seg::Line((self.delta_f.tan(), th0), (d0.tan(), th0)));
        }
        let mut flank = Vec::with_capacity(n_flank + 1);
        for k in 0..=n_flank {
            // Evenly spaced: see `spaced`.
            let dp = d0 + (da - d0) * k as f64 / n_flank as f64;
            flank.push((dp.tan(), tau / 2.0 - self.psi(dp)));
        }
        flank[0] = (d0.tan(), th0);
        segs.push(Seg::Fit(flank));
        Ok(HalfProfile { segs })
    }
}

/// Area enclosed by a full gear outline made of `z` copies of `half` and its mirror, with
/// circular arcs on the root and tip circles. For tests.
pub fn outline_area(half: &HalfProfile, z: u32) -> f64 {
    let tau = 2.0 * PI / z as f64;
    let poly = half.polyline();
    let (r0, t0) = poly[0];
    let (r1, t1) = poly[poly.len() - 1];
    // Polygon part: the sector triangles under the flank, twice per pitch, plus arc sectors.
    let mut flank = 0.0;
    for w in poly.windows(2) {
        let (ra, ta) = w[0];
        let (rb, tb) = w[1];
        // Signed area of triangle (origin, a, b).
        flank += 0.5 * ra * rb * (tb - ta).sin();
    }
    let root_sector = 0.5 * r0 * r0 * (2.0 * t0);
    let tip_sector = 0.5 * r1 * r1 * (tau - 2.0 * t1);
    z as f64 * (2.0 * flank + root_sector + tip_sector)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn std_tooth(m: f64, z: u32) -> Tooth {
        Tooth { m, z, alpha: 20f64.to_radians(), x: 0.0, ha: 1.0, hf: 1.25, rho: 0.38, backlash: 0.0 }
    }

    #[test]
    fn standard_dimensions() {
        let (hp, d) = std_tooth(2.0, 20).profile(N_FILLET, N_FLANK).unwrap();
        assert!((d.r - 20.0).abs() < 1e-12);
        assert!((d.ra - 22.0).abs() < 1e-12);
        assert!((d.rf - 17.5).abs() < 1e-12);
        assert!((d.rb - 20.0 * 20f64.to_radians().cos()).abs() < 1e-12);
        assert!(!d.undercut);
        assert!((hp.root().0 - 17.5).abs() < 1e-9);
        assert!((hp.tip().0 - 22.0).abs() < 1e-9);
        // Angles grow from the space centre towards the tooth.
        let poly = hp.polyline();
        for w in poly.windows(2) {
            assert!(w[1].1 >= w[0].1 - 1e-9, "theta must not decrease: {:?}", w);
            assert!(w[1].0 >= w[0].0 - 1e-9, "radius must not decrease: {:?}", w);
        }
    }

    #[test]
    fn tooth_thickness_on_pitch_circle() {
        // The involute passes through the pitch circle at theta = tau/2 - s/(2r).
        let t = std_tooth(3.0, 30);
        let (hp, d) = t.profile(N_FILLET, 400).unwrap();
        let poly = hp.polyline();
        let w = poly.windows(2).find(|w| w[0].0 <= d.r && w[1].0 >= d.r).unwrap();
        let f = (d.r - w[0].0) / (w[1].0 - w[0].0);
        let th = w[0].1 + (w[1].1 - w[0].1) * f;
        let s = 2.0 * d.r * (PI / 30.0 - th);
        assert!((s - PI * 3.0 / 2.0).abs() < 1e-5, "s = {s}");
    }

    #[test]
    fn undercut_only_for_few_teeth() {
        assert!(std_tooth(2.0, 8).profile(N_FILLET, N_FLANK).unwrap().1.undercut);
        assert!(std_tooth(2.0, 12).profile(N_FILLET, N_FLANK).unwrap().1.undercut);
        assert!(!std_tooth(2.0, 18).profile(N_FILLET, N_FLANK).unwrap().1.undercut);
        assert!(!std_tooth(2.0, 60).profile(N_FILLET, N_FLANK).unwrap().1.undercut);
        // A positive shift removes it.
        let mut t = std_tooth(2.0, 12);
        t.x = 0.4;
        assert!(!t.profile(N_FILLET, N_FLANK).unwrap().1.undercut);
    }

    #[test]
    fn area_matches_reference() {
        // 20 teeth, module 2: the area SolidCraft measured for this outline (1237.19 mm2).
        let (hp, _) = std_tooth(2.0, 20).profile(200, 200).unwrap();
        let a = outline_area(&hp, 20);
        assert!((a - 1237.1945).abs() < 0.01, "area {a}");
    }

    #[test]
    fn pointed_tip_is_lowered() {
        let mut t = std_tooth(2.0, 10);
        t.x = 0.9;
        t.hf = 1.4;
        let (_, d) = t.profile(N_FILLET, N_FLANK).unwrap();
        assert!(d.ra < 10.0 + 2.0 * 1.9);
        assert!(!d.notes.is_empty());
    }

    #[test]
    fn internal_profile_runs_tip_to_root() {
        let m = 2.0;
        let r = 40.0;
        let hp = internal_profile(m, 40, 20f64.to_radians(), PI * m / 2.0, r - m, r + 1.25 * m, N_FLANK).unwrap();
        assert!((hp.root().0 - 38.0).abs() < 1e-12);
        assert!((hp.tip().0 - 42.5).abs() < 1e-12);
    }

    #[test]
    fn bevel_profile_is_monotonic() {
        let delta = (20.0f64 / 30.0).atan();
        let al = 20f64.to_radians();
        let cone = 2.0 * 20.0 / (2.0 * delta.sin());
        let t = BevelTooth {
            z: 20,
            delta,
            delta_b: (delta.sin() * al.cos()).asin(),
            delta_a: delta + (2.0 / cone).atan(),
            delta_f: delta - (2.5 / cone).atan(),
            half_pitch_angle: PI / 40.0,
        };
        let hp = t.unit_profile(N_FLANK).unwrap();
        for w in hp.polyline().windows(2) {
            assert!(w[1].0 >= w[0].0 - 1e-12 && w[1].1 >= w[0].1 - 1e-12);
        }
    }
}
