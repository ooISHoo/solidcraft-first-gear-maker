//! The center distance calculator (entry `center-distance`, a `read` entry): the centre distance
//! of a gear pair from its numbers. It reads no geometry and makes no host call.
//!
//! [`calculate`] is the one calculation. The entry returns its result, and the dialog hook
//! ([`dialog_patch`]) writes the same numbers, as text, into the dialog's result rows, so the two
//! cannot disagree. Formulas: doc/09-center-distance.md.

use crate::gears::Fail;
use serde_json::{json, Map, Value};
use std::f64::consts::PI;

pub const ENTRY: &str = "center-distance";
pub const PAIRS: [&str; 4] = ["external", "internal", "rack", "worm"];

/// The dialog's result rows, in order (string fields, outputs only).
pub const RESULT_ROWS: [&str; 6] =
    ["result_center_distance", "result_standard", "result_pressure_angle", "result_ratio", "result_pinion_axis", "result_notes"];

fn invalid(field: &str, reason: impl Into<String>) -> Fail {
    Fail::Invalid { field: field.into(), reason: reason.into() }
}

fn num(p: &Value, key: &str, default: f64, min: f64, max: f64) -> Result<f64, Fail> {
    let v = match p.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => v.as_f64().ok_or_else(|| invalid(key, "must be a number"))?,
    };
    if !v.is_finite() || v < min || v > max {
        return Err(invalid(key, format!("must be between {min} and {max} (got {v})")));
    }
    Ok(v)
}

fn int(p: &Value, key: &str, default: u32, min: u32, max: u32) -> Result<u32, Fail> {
    let v = num(p, key, default as f64, min as f64, max as f64)?;
    if v.fract() != 0.0 {
        return Err(invalid(key, "must be a whole number"));
    }
    Ok(v as u32)
}

/// The inputs, with the same defaults as the manifest.
#[derive(Clone, Debug)]
pub struct Input {
    pub pair: &'static str,
    pub module: f64,
    pub teeth_1: u32,
    pub teeth_2: u32,
    pub starts: u32,
    pub helix_angle: f64,
    pub pressure_angle: f64,
    pub profile_shift_1: f64,
    pub profile_shift_2: f64,
    pub diameter_factor: f64,
    pub rack_base_height: f64,
    pub rack_dedendum: f64,
}

/// Reads the inputs. Fields a pair does not use are ignored, and so are the result rows.
pub fn read(p: &Value) -> Result<Input, Fail> {
    if !p.is_object() && !p.is_null() {
        return Err(invalid("params", "must be an object"));
    }
    let pair = match p.get("pair") {
        None | Some(Value::Null) => PAIRS[0],
        Some(v) => {
            let s = v.as_str().ok_or_else(|| invalid("pair", "must be text"))?;
            PAIRS.iter().copied().find(|c| *c == s).ok_or_else(|| invalid("pair", format!("must be one of {}", PAIRS.join(" / "))))?
        }
    };
    Ok(Input {
        pair,
        module: num(p, "module", 2.0, 0.05, 100.0)?,
        teeth_1: int(p, "teeth_1", 20, 4, 200)?,
        teeth_2: int(p, "teeth_2", 40, 4, 400)?,
        starts: int(p, "starts", 1, 1, 8)?,
        helix_angle: num(p, "helix_angle", 0.0, 0.0, 50.0)?,
        pressure_angle: num(p, "pressure_angle", 20.0, 10.0, 35.0)?,
        profile_shift_1: num(p, "profile_shift_1", 0.0, -1.0, 1.5)?,
        profile_shift_2: num(p, "profile_shift_2", 0.0, -1.0, 1.5)?,
        diameter_factor: num(p, "diameter_factor", 10.0, 4.0, 40.0)?,
        rack_base_height: num(p, "rack_base_height", 5.0, 0.1, 5000.0)?,
        rack_dedendum: num(p, "rack_dedendum", 1.25, 0.3, 2.5)?,
    })
}

fn inv(a: f64) -> f64 {
    a.tan() - a
}

/// The angle whose involute is `y` (0 < y), by bisection on (0, 1.5 rad).
fn inv_inverse(y: f64) -> Option<f64> {
    let (mut lo, mut hi) = (0.0f64, 1.5f64);
    if !(y > 0.0) || y >= inv(hi) {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if inv(mid) < y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

fn r4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4 + 0.0
}

/// Number text with at most three decimals: 63.851, 60, 0.5.
pub fn fmt3(v: f64) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// "2:1", "41:20".
fn ratio_text(driven: u32, driver: u32) -> String {
    let g = gcd(driven, driver).max(1);
    format!("{}:{}", driven / g, driver / g)
}

/// The tooth count below which a gear cut by a rack is undercut, with addendum 1:
/// 2 (1 - x) cos(beta) / sin^2(alpha_t).
fn undercut_limit(x: f64, beta: f64, alpha_t: f64) -> f64 {
    2.0 * (1.0 - x) * beta.cos() / alpha_t.sin().powi(2)
}

/// What the notes say, for the dialog's short Notes row.
#[derive(Default, Debug, PartialEq)]
pub struct Flags {
    /// The members below the undercut limit (1, 2).
    pub undercut: Vec<u8>,
    /// An internal pair whose tooth counts are close.
    pub interference: bool,
}

/// The one calculation, shared by the entry and the dialog hook: the entry's result JSON.
pub fn calculate(params: &Value) -> Result<Value, Fail> {
    calculate_with_flags(params).map(|(v, _)| v)
}

/// [`calculate`], plus what its notes say in short.
pub fn calculate_with_flags(params: &Value) -> Result<(Value, Flags), Fail> {
    let i = read(params)?;
    let mut flags = Flags::default();
    let m = i.module;
    let (z1, z2) = (i.teeth_1 as f64, i.teeth_2 as f64);
    let beta = i.helix_angle.to_radians();
    let alpha_n = i.pressure_angle.to_radians();
    let alpha_t = (alpha_n.tan() / beta.cos()).atan();
    let mt = m / beta.cos();
    let mut notes: Vec<String> = Vec::new();
    let mut out = json!({"pair": i.pair, "module": m});
    let undercut = |notes: &mut Vec<String>, flags: &mut Flags, member: u8, z: u32, x: f64| {
        let limit = undercut_limit(x, beta, alpha_t);
        if (z as f64) < limit {
            notes.push(format!("Gear {member} ({z} teeth) is below the undercut limit of {} teeth for addendum 1 and profile shift {}", fmt3(limit), fmt3(x)));
            flags.undercut.push(member);
        }
    };
    let text;
    match i.pair {
        "external" | "internal" => {
            let (d1, d2) = (mt * z1, mt * z2);
            let (standard, shift, teeth) = if i.pair == "external" {
                ((d1 + d2) / 2.0, i.profile_shift_1 + i.profile_shift_2, z1 + z2)
            } else {
                if i.teeth_2 <= i.teeth_1 {
                    return Err(invalid("teeth_2", "the ring gear must have more teeth than the pinion (teeth_2 > teeth_1)"));
                }
                ((d2 - d1) / 2.0, i.profile_shift_2 - i.profile_shift_1, z2 - z1)
            };
            let y = inv(alpha_t) + 2.0 * alpha_n.tan() * shift / teeth;
            let field = if i.pair == "external" { "profile_shift_1" } else { "profile_shift_2" };
            let alpha_w = inv_inverse(y).ok_or_else(|| {
                invalid(field, format!("these profile shifts give no working pressure angle (inv alpha_w = {:.6})", y))
            })?;
            let working = standard * alpha_t.cos() / alpha_w.cos();
            undercut(&mut notes, &mut flags, 1, i.teeth_1, i.profile_shift_1);
            if i.pair == "external" {
                undercut(&mut notes, &mut flags, 2, i.teeth_2, i.profile_shift_2);
            } else if i.teeth_2 - i.teeth_1 < 10 {
                flags.interference = true;
                notes.push(format!(
                    "The tooth counts differ by {}; internal pairs that differ by less than about 10 teeth risk interference, so check the mesh",
                    i.teeth_2 - i.teeth_1
                ));
            }
            out["center_distance"] = json!(r4(working));
            out["standard_center_distance"] = json!(r4(standard));
            out["working_pressure_angle"] = json!(r4(alpha_w.to_degrees()));
            out["pitch_diameter_1"] = json!(r4(d1));
            out["pitch_diameter_2"] = json!(r4(d2));
            out["ratio"] = json!(r4(z2 / z1));
            text = format!("Center distance {} mm (standard {} mm), ratio {}", fmt3(working), fmt3(standard), ratio_text(i.teeth_2, i.teeth_1));
        }
        "rack" => {
            let d1 = mt * z1;
            let standard = d1 / 2.0;
            let working = standard + i.profile_shift_1 * m;
            // The rack entry's datum (gears.rs `rack`): its position is the corner of the bottom
            // face, the teeth point along its tooth direction, the root line is at `base_height`
            // and the pitch line at `base_height + dedendum x module` above the position.
            let pitch_line = i.rack_base_height + i.rack_dedendum * m;
            undercut(&mut notes, &mut flags, 1, i.teeth_1, i.profile_shift_1);
            out["center_distance"] = json!(r4(working));
            out["standard_center_distance"] = json!(r4(standard));
            out["working_pressure_angle"] = json!(r4(alpha_t.to_degrees()));
            out["pitch_diameter_1"] = json!(r4(d1));
            out["pitch_diameter_2"] = Value::Null;
            out["ratio"] = Value::Null;
            out["rack_pitch_line_height"] = json!(r4(pitch_line));
            out["pinion_axis_height"] = json!(r4(pitch_line + working));
            out["rack_travel_per_revolution"] = json!(r4(PI * d1));
            text = format!(
                "Pinion axis {} mm above the rack's pitch line (standard {} mm), {} mm above the rack's position",
                fmt3(working),
                fmt3(standard),
                fmt3(pitch_line + working)
            );
        }
        _ => {
            // Worm and worm wheel, as the worm-wheel entry builds them.
            let (d1, d2) = (i.diameter_factor * m, m * z2);
            let a = (d1 + d2) / 2.0;
            out["center_distance"] = json!(r4(a));
            out["standard_center_distance"] = json!(r4(a));
            out["working_pressure_angle"] = Value::Null;
            out["pitch_diameter_1"] = json!(r4(d1));
            out["pitch_diameter_2"] = json!(r4(d2));
            out["ratio"] = json!(r4(z2 / i.starts as f64));
            out["starts"] = json!(i.starts);
            text = format!("Center distance {} mm, ratio {}", fmt3(a), ratio_text(i.teeth_2, i.starts));
        }
    }
    out["notes"] = json!(notes);
    out["text"] = json!(text);
    Ok((out, flags))
}

/// The longest text a result row shows in full (about 23 monospace characters fit).
pub const ROW_CHARS: usize = 22;

/// A short name of an input for the no-solution row.
fn short(field: &str) -> &str {
    match field {
        "teeth_1" => "teeth 1",
        "teeth_2" => "teeth 2",
        "profile_shift_1" => "shift 1",
        "profile_shift_2" => "shift 2",
        "diameter_factor" => "q",
        "helix_angle" => "helix",
        "pressure_angle" => "pressure",
        "rack_base_height" => "base",
        "rack_dedendum" => "dedendum",
        "pair" | "module" | "starts" => field,
        _ => "inputs",
    }
}

/// The Notes row: a short code; the full sentences are in the result's `notes`.
fn notes_code(flags: &Flags) -> String {
    match (flags.undercut.as_slice(), flags.interference) {
        ([], false) => "-".into(),
        ([], true) => "Check interference".into(),
        ([g], false) => format!("Undercut: gear {g}"),
        ([g], true) => format!("Undercut {g}, check mesh"),
        (_, false) => "Undercut: gears 1, 2".into(),
        (_, true) => "Undercut, check mesh".into(),
    }
}

/// The dialog hook's reply: the result rows, as short text (at most [`ROW_CHARS`]), greyed
/// out. When the inputs have no solution the centre-distance row says which input; Run shows the
/// full reason. The reply itself never fails.
pub fn dialog_patch(values: &Value) -> Value {
    let row = |v: String| json!({"value": v, "enabled": false});
    let mut out = Map::new();
    match calculate_with_flags(values) {
        Ok((r, flags)) => {
            let mm = |k: &str| r[k].as_f64().map(|v| format!("{} mm", fmt3(v))).unwrap_or_else(|| "-".into());
            out.insert("result_center_distance".into(), row(mm("center_distance")));
            out.insert("result_standard".into(), row(mm("standard_center_distance")));
            out.insert(
                "result_pressure_angle".into(),
                row(r["working_pressure_angle"].as_f64().map(|v| format!("{} deg", fmt3(v))).unwrap_or_else(|| "-".into())),
            );
            let ratio = r["text"].as_str().and_then(|t| t.split("ratio ").nth(1)).map(str::to_owned).unwrap_or_else(|| "-".into());
            out.insert("result_ratio".into(), row(ratio));
            out.insert("result_pinion_axis".into(), row(mm("pinion_axis_height")));
            out.insert("result_notes".into(), row(notes_code(&flags)));
        }
        Err(e) => {
            let what = match &e {
                Fail::Invalid { field, .. } => short(field),
                _ => "inputs",
            };
            out.insert("result_center_distance".into(), row(format!("No solution ({what})")));
            for k in &RESULT_ROWS[1..] {
                out.insert((*k).into(), row("-".into()));
            }
        }
    }
    Value::Object(out)
}