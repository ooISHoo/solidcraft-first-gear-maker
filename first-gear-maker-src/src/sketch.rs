//! Builds a finished, fully fixed sketch as SolidCraft stores one in a design file, to hand to
//! `timeline.add` in a single host call (see doc/04-modeling-findings.md).

use crate::involute::{HalfProfile, Seg};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Coordinates are rounded to 0.1 nm: it keeps the JSON small and makes equal points equal.
const GRID: f64 = 1e7;

pub type V3 = [f64; 3];

/// Where a gear is built: its own right-handed axes `u`, `v`, `w` (the gear's X, Y and axis) at
/// `o`, in world coordinates. Every sketch plane below is given in this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub o: V3,
    pub u: V3,
    pub v: V3,
    pub w: V3,
}

impl Frame {
    /// The world's own axes at the origin.
    pub fn world() -> Frame {
        Frame { o: [0.0; 3], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0], w: [0.0, 0.0, 1.0] }
    }

    /// A frame at `o` whose axis is `w` (a unit vector). `u` is horizontal: along world X when
    /// the axis is vertical, else square to both the axis and world Z.
    pub fn along(o: V3, w: V3) -> Frame {
        let clean = |x: f64| if x.abs() < 1e-12 { 0.0 } else { x };
        let w = w.map(clean);
        let u = if w[2].abs() > 1.0 - 1e-9 {
            [1.0, 0.0, 0.0]
        } else {
            let n = (w[0] * w[0] + w[1] * w[1]).sqrt();
            [-w[1] / n, w[0] / n, 0.0].map(clean)
        };
        let v = [w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]].map(clean);
        Frame { o, u, v, w }
    }

    pub fn is_world(&self) -> bool {
        *self == Frame::world()
    }

    /// The world position of the frame's point `(x, y, z)`.
    pub fn at(&self, x: f64, y: f64, z: f64) -> V3 {
        [0, 1, 2].map(|i| self.o[i] + x * self.u[i] + y * self.v[i] + z * self.w[i])
    }
}

/// A sketch plane, in the gear's frame.
pub enum Plane {
    /// The frame's XY plane: sketch x, y are the frame's u, v.
    Xy,
    /// A plane parallel to XY at height `z` along the axis.
    XyAt(f64),
    /// A plane through the axis: sketch x is the radial direction at `angle` (radians, from
    /// u towards v), sketch y is the axis.
    Axial(f64),
}

pub struct Sketch {
    name: String,
    plane: Plane,
    points: Vec<Value>,
    curves: Vec<Value>,
    index: HashMap<(i64, i64), usize>,
    counters: [u32; 5], // p, l, a, c, s
}

impl Sketch {
    pub fn new(name: impl Into<String>, plane: Plane) -> Self {
        Sketch {
            name: name.into(),
            plane,
            points: vec![json!({"id": "origin", "pos": [0.0, 0.0], "fixed": true})],
            curves: Vec::new(),
            index: HashMap::from([((0, 0), 0)]),
            counters: [0; 5],
        }
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// The index of the point at `p`, made if there is none there yet.
    fn pt(&mut self, p: (f64, f64)) -> usize {
        let key = ((p.0 * GRID).round() as i64, (p.1 * GRID).round() as i64);
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        self.counters[0] += 1;
        self.points.push(json!({
            "id": format!("p{}", self.counters[0]),
            "pos": [key.0 as f64 / GRID, key.1 as f64 / GRID],
            "fixed": true
        }));
        self.index.insert(key, self.points.len() - 1);
        self.points.len() - 1
    }

    fn id(&mut self, kind: usize) -> String {
        self.counters[kind] += 1;
        format!("{}{}", ["p", "l", "a", "c", "s"][kind], self.counters[kind])
    }

    pub fn line(&mut self, a: (f64, f64), b: (f64, f64)) -> String {
        let (a, b) = (self.pt(a), self.pt(b));
        let id = self.id(1);
        self.curves.push(json!({"id": id, "type": "line", "a": a, "b": b, "construction": false, "fixed": true}));
        id
    }

    /// An arc about `c`, counter-clockwise from `a` to `b`.
    pub fn arc(&mut self, c: (f64, f64), a: (f64, f64), b: (f64, f64)) {
        let (c, a, b) = (self.pt(c), self.pt(a), self.pt(b));
        if a == b {
            return;
        }
        let id = self.id(2);
        self.curves.push(json!({"id": id, "type": "arc", "c": c, "a": a, "b": b, "construction": false, "fixed": true}));
    }

    pub fn circle(&mut self, c: (f64, f64), r: f64) {
        let c = self.pt(c);
        let id = self.id(3);
        self.curves.push(json!({"id": id, "type": "circle", "c": c, "r": r, "construction": false, "fixed": true}));
    }

    /// A smooth curve through the points.
    pub fn fit(&mut self, pts: &[(f64, f64)]) {
        let mut idx: Vec<usize> = Vec::with_capacity(pts.len());
        for &p in pts {
            let i = self.pt(p);
            if idx.last() != Some(&i) {
                idx.push(i);
            }
        }
        if idx.len() < 2 {
            return;
        }
        if idx.len() == 2 {
            let id = self.id(1);
            self.curves.push(json!({"id": id, "type": "line", "a": idx[0], "b": idx[1], "construction": false, "fixed": true}));
            return;
        }
        let id = self.id(4);
        self.curves.push(json!({"id": id, "type": "spline", "pts": idx, "degree": 3, "construction": false, "fixed": true}));
    }

    /// A closed polygon of straight lines.
    pub fn polygon(&mut self, pts: &[(f64, f64)]) {
        for i in 0..pts.len() {
            self.line(pts[i], pts[(i + 1) % pts.len()]);
        }
    }

    /// A full gear outline about the origin: `z` pitches of `half` and its mirror image, joined
    /// by arcs on the root and tip circles. `phi0` is the angle of the first tooth space's
    /// centre (radians, counter-clockwise from +X) and `scale` multiplies every radius.
    pub fn gear_outline(&mut self, half: &HalfProfile, z: u32, phi0: f64, scale: f64) {
        let tau = 2.0 * PI / z as f64;
        // Every point is written as (radius, pitch index, signed angle from that space's centre)
        // so that a point reached from two neighbouring pitches is computed identically.
        let at = |rad: f64, j: u32, th: f64| {
            let phi = phi0 + (j % z) as f64 * tau + th;
            (scale * rad * phi.cos(), scale * rad * phi.sin())
        };
        let (r0, t0) = half.root();
        let (r1, t1) = half.tip();
        for j in 0..z {
            if t0 > 1e-9 {
                self.arc((0.0, 0.0), at(r0, j, -t0), at(r0, j, t0));
            }
            for side in [1.0, -1.0] {
                // Right flank of space j, then the left flank of space j + 1.
                let jj = if side > 0.0 { j } else { j + 1 };
                for seg in &half.segs {
                    match seg {
                        Seg::Line(a, b) => {
                            self.line(at(a.0, jj, side * a.1), at(b.0, jj, side * b.1));
                        }
                        Seg::Fit(p) => {
                            let pts: Vec<(f64, f64)> = p.iter().map(|q| at(q.0, jj, side * q.1)).collect();
                            self.fit(&pts);
                        }
                    }
                }
                if side > 0.0 && tau / 2.0 - t1 > 1e-9 {
                    self.arc((0.0, 0.0), at(r1, j, t1), at(r1, j + 1, -t1));
                }
            }
        }
    }

    /// The sketch as a timeline feature, its plane placed in `frame`.
    pub fn feature(self, frame: &Frame) -> Value {
        let custom = |origin: V3, x: V3, y: V3| json!({"type": "custom", "plane": {"origin": origin, "x_dir": x, "y_dir": y}});
        let plane = match self.plane {
            Plane::Xy if frame.is_world() => json!({"type": "origin", "name": "XY"}),
            Plane::Xy => custom(frame.o, frame.u, frame.v),
            Plane::XyAt(z) => custom(frame.at(0.0, 0.0, z), frame.u, frame.v),
            Plane::Axial(a) => {
                let radial = [0, 1, 2].map(|i| a.cos() * frame.u[i] + a.sin() * frame.v[i]);
                custom(frame.o, radial, frame.w)
            }
        };
        let mut counters = serde_json::Map::new();
        for (k, name) in ["p", "l", "a", "c", "s"].iter().enumerate() {
            if self.counters[k] > 0 {
                counters.insert((*name).into(), json!(self.counters[k]));
            }
        }
        json!({
            "type": "sketch",
            "name": self.name,
            "plane": plane,
            "sketch": {"points": self.points, "curves": self.curves, "constraints": [], "counters": counters}
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::involute::{Tooth, N_FILLET, N_FLANK};

    #[test]
    fn outline_closes_on_shared_points() {
        for z in [7u32, 20, 61, 200] {
            let t = Tooth { m: 1.5, z, alpha: 20f64.to_radians(), x: 0.1, ha: 1.0, hf: 1.25, rho: 0.38, backlash: 0.05 };
            let (hp, _) = t.profile(N_FILLET, N_FLANK).unwrap();
            let mut s = Sketch::new("t", Plane::Xy);
            s.gear_outline(&hp, z, 0.3, 1.0);
            let f = s.feature(&Frame::world());
            let curves = f["sketch"]["curves"].as_array().unwrap();
            // In a closed loop every point is the end of exactly two curves.
            let mut ends: HashMap<u64, u32> = HashMap::new();
            for c in curves {
                let (a, b) = match c["type"].as_str().unwrap() {
                    "spline" => {
                        let p = c["pts"].as_array().unwrap();
                        (p[0].as_u64().unwrap(), p[p.len() - 1].as_u64().unwrap())
                    }
                    _ => (c["a"].as_u64().unwrap(), c["b"].as_u64().unwrap()),
                };
                *ends.entry(a).or_default() += 1;
                *ends.entry(b).or_default() += 1;
            }
            assert!(ends.values().all(|&n| n == 2), "z = {z}: an end point is not shared by two curves");
            assert_eq!(curves.len() as u32, 6 * z, "z = {z}");
        }
    }

    #[test]
    fn frames_are_right_handed_and_keep_the_world_as_it_is() {
        assert!(Frame::along([0.0; 3], [0.0, 0.0, 1.0]).is_world());
        let s = 0.5f64.sqrt();
        for w in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [s, 0.0, s], [0.6, 0.48, 0.64]] {
            let f = Frame::along([1.0, 2.0, 3.0], w);
            let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let cross = [f.u[1] * f.v[2] - f.u[2] * f.v[1], f.u[2] * f.v[0] - f.u[0] * f.v[2], f.u[0] * f.v[1] - f.u[1] * f.v[0]];
            assert!((dot(f.u, f.u) - 1.0).abs() < 1e-12 && (dot(f.v, f.v) - 1.0).abs() < 1e-12, "{w:?}");
            assert!(dot(f.u, f.v).abs() < 1e-12 && dot(f.u, f.w).abs() < 1e-12, "{w:?}");
            for i in 0..3 {
                assert!((cross[i] - f.w[i]).abs() < 1e-12, "u x v must be the axis for {w:?}");
            }
            assert_eq!(f.at(0.0, 0.0, 0.0), [1.0, 2.0, 3.0]);
        }
    }
}
