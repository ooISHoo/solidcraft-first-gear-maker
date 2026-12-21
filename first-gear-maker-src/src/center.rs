//! The center distance calculator (entry `center-distance`, a `read` entry): the centre distance
//! of a gear pair from its numbers. The entry reads no geometry and makes no host call.
//!
//! [`calculate`] is the one calculation. The entry returns its result, and the dialog hook
//! ([`dialog_patch`]) writes the same numbers, as text, into the dialog's result rows, so the two
//! cannot disagree. Formulas: doc/09-center-distance.md.
//!
//! The optional fields Gear 1 and Gear 2 take a gear made by this plugin: the hook
//! ([`dialog_hook`]) reads its record and fills that member's values in (doc/09, "Filling from a
//! picked gear"). The calculation itself ignores the picks.

use crate::edit::{self, Picked};
use crate::gears::{Fail, Host};
use crate::last;
use crate::presets::{self, Preset};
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

// -------------------------------------------------------------------------------------------------
// Filling from a picked gear

/// The two optional pick fields (bodies or faces), first in the dialog.
pub const PICKS: [&str; 2] = ["gear_1", "gear_2"];

/// What a picked gear is to the calculator.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Spur, helical or herringbone.
    External,
    Internal,
    Rack,
    Worm,
    WormWheel,
}

/// A picked gear, with the values the calculator can use.
struct Gear {
    /// The pick field it came from.
    field: &'static str,
    kind: Kind,
    /// "the helical gear \"Helical Gear\"", for the hints.
    name: String,
    /// The values it gives under the calculator's names, whatever member it becomes: `module`,
    /// `helix_angle`, `pressure_angle`, `hand`, and per kind `teeth`, `profile_shift`,
    /// `rack_base_height`, `rack_dedendum`, `starts`, `diameter_factor`.
    values: Map<String, Value>,
}

impl Gear {
    fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }
    fn num(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Value::as_f64)
    }
}

/// The gear a record describes. The record keeps the parameters as the entry received them
/// (SolidCraft fills a left-out key with the schema default first); a key it lacks anyway takes
/// that entry's schema default. `Err` for a bevel gear.
fn gear_of(field: &'static str, record: &Value) -> Result<Gear, String> {
    let entry = record["entry"].as_str().unwrap_or("");
    let props = last::properties(entry).unwrap_or_default();
    let params = &record["params"];
    let get = |key: &str| -> Value {
        match params.get(key) {
            Some(v) if !v.is_null() => v.clone(),
            _ => props.get(key).and_then(|p| p.get("default")).cloned().unwrap_or(Value::Null),
        }
    };
    let what = match entry {
        "worm-wheel" => "worm wheel".to_owned(),
        "rack" | "worm" => entry.to_owned(),
        other => format!("{other} gear"),
    };
    let name = match record["label"].as_str().filter(|l| !l.is_empty()) {
        Some(label) => format!("the {what} \"{label}\""),
        None => format!("the {what}"),
    };
    let mut values = Map::new();
    values.insert("module".into(), get("module"));
    values.insert("pressure_angle".into(), get("pressure_angle"));
    values.insert("hand".into(), get("hand"));
    let mut helix = |twisted: bool| {
        values.insert("helix_angle".into(), if twisted { get("helix_angle") } else { json!(0) });
    };
    let kind = match entry {
        "spur" | "helical" | "herringbone" => {
            helix(entry != "spur");
            Kind::External
        }
        "internal" => {
            // A straight ring gear has no helix, whatever the record holds for it.
            helix(get("tooth_style") != "straight");
            Kind::Internal
        }
        "rack" => {
            helix(true);
            values.insert("rack_base_height".into(), get("base_height"));
            // A recommended preset builds the rack with its own dedendum.
            let preset = Preset::read(params.get(presets::FIELD)).unwrap_or(Preset::Custom);
            let module = get("module").as_f64().unwrap_or(2.0);
            let dedendum = presets::recommended(preset, module).map_or_else(|| get("dedendum"), |r| json!(r.dedendum));
            values.insert("rack_dedendum".into(), dedendum);
            Kind::Rack
        }
        "worm" => Kind::Worm,
        "worm-wheel" => Kind::WormWheel,
        _ => return Err(format!("{name} has no center distance (the axes of a bevel pair meet): nothing was filled in")),
    };
    if matches!(kind, Kind::External | Kind::Internal | Kind::WormWheel) {
        values.insert("teeth".into(), get("teeth"));
    }
    if matches!(kind, Kind::External | Kind::Internal) {
        values.insert("profile_shift".into(), get("profile_shift"));
    }
    if matches!(kind, Kind::Worm | Kind::WormWheel) {
        values.insert("starts".into(), get("starts"));
        values.insert("diameter_factor".into(), get("diameter_factor"));
    }
    Ok(Gear { field, kind, name, values })
}

/// The pair two picked gears make (either may be absent): the pair, gear 1 and gear 2. For a rack
/// pair, gear 2 is the rack; for a worm pair, gear 1 is the worm. `None` if they can't mesh in any
/// pair the calculator has.
fn pair_of<'g>(a: Option<&'g Gear>, b: Option<&'g Gear>) -> Option<(&'static str, Option<&'g Gear>, Option<&'g Gear>)> {
    use Kind::*;
    Some(match (a.map(|g| g.kind), b.map(|g| g.kind)) {
        (Some(External) | None, Some(External) | None) => ("external", a, b),
        // The ring gear is gear 2 whichever field it was picked into.
        (Some(Internal), Some(External) | None) => ("internal", b, a),
        (Some(External) | None, Some(Internal)) => ("internal", a, b),
        (Some(Rack), Some(External) | None) => ("rack", b, a),
        (Some(External) | None, Some(Rack)) => ("rack", a, b),
        (Some(Worm), Some(WormWheel) | None) => ("worm", a, b),
        (Some(WormWheel), Some(Worm)) => ("worm", b, a),
        (Some(WormWheel), None) => ("worm", None, a),
        (None, Some(Worm)) => ("worm", b, None),
        (None, Some(WormWheel)) => ("worm", None, b),
        _ => return None,
    })
}

/// What a pair fills in (calculator key -> value), and the notes about a mismatch.
fn fills(pair: &'static str, one: Option<&Gear>, two: Option<&Gear>) -> (Map<String, Value>, Vec<String>) {
    let mut out = Map::new();
    out.insert("pair".into(), json!(pair));
    // Shared values: from gear 1 when it is there, else from gear 2.
    let shared: &[&str] = if pair == "worm" { &["module"] } else { &["module", "helix_angle", "pressure_angle"] };
    for key in shared {
        if let Some(v) = [one, two].into_iter().flatten().find_map(|g| g.get(key)) {
            out.insert((*key).into(), v.clone());
        }
    }
    let mut copy = |g: Option<&Gear>, from: &str, to: &str| {
        if let Some(v) = g.and_then(|g| g.get(from)) {
            out.insert(to.into(), v.clone());
        }
    };
    match pair {
        "external" | "internal" => {
            copy(one, "teeth", "teeth_1");
            copy(one, "profile_shift", "profile_shift_1");
            copy(two, "teeth", "teeth_2");
            copy(two, "profile_shift", "profile_shift_2");
        }
        "rack" => {
            copy(one, "teeth", "teeth_1");
            copy(one, "profile_shift", "profile_shift_1");
            copy(two, "rack_base_height", "rack_base_height");
            copy(two, "rack_dedendum", "rack_dedendum");
        }
        _ => {
            copy(two, "teeth", "teeth_2");
            // The worm's starts and diameter factor; a wheel alone has them too.
            copy(one.or(two), "starts", "starts");
            copy(one.or(two), "diameter_factor", "diameter_factor");
        }
    }
    let mut notes = Vec::new();
    if let (Some(g1), Some(g2)) = (one, two) {
        let differ = |key: &str| matches!((g1.num(key), g2.num(key)), (Some(x), Some(y)) if (x - y).abs() > 1e-9);
        let keys: &[(&str, &str)] = if pair == "worm" {
            &[("module", "module"), ("pressure_angle", "pressure angle"), ("starts", "starts"), ("diameter_factor", "diameter factor")]
        } else {
            &[("module", "module"), ("helix_angle", "helix angle"), ("pressure_angle", "pressure angle")]
        };
        let what: Vec<&str> = keys.iter().filter(|(key, _)| differ(key)).map(|(_, words)| *words).collect();
        if !what.is_empty() {
            notes.push(format!("The two gears differ in {}, so they don't mesh; gear 1's values were used", what.join(", ")));
        }
        let helical = g1.num("helix_angle").is_some_and(|b| b > 0.0) && g2.num("helix_angle").is_some_and(|b| b > 0.0);
        let same_hand = g1.get("hand") == g2.get("hand");
        match pair {
            "external" if helical && same_hand => notes.push("Both gears have the same hand: an external helical pair needs opposite hands".into()),
            "internal" if helical && !same_hand => notes.push("The hands differ: a pinion and its ring gear need the same hand".into()),
            "worm" if !same_hand => notes.push("The hands differ: a worm and its wheel need the same hand".into()),
            _ => {}
        }
    }
    (out, notes)
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The calculator's hook as SolidCraft calls it: [`dialog_patch`], and for a gear picked in Gear 1
/// or Gear 2, that gear's values as `value` patches, with hints on the pick fields. Without a pick
/// nothing is read and the reply is exactly [`dialog_patch`]'s.
///
/// The app never puts a hook `value` into a field the user edited, nor into a key a script passed.
/// The result rows are worked out from the values as the dialog will show them ([`last::view`]: a
/// received value that is no longer the field's schema default counts as edited).
pub fn dialog_hook<H: Host>(host: &mut H, values: &Value) -> Value {
    let picks: Vec<(&'static str, &Value)> =
        PICKS.iter().filter_map(|f| values.get(*f).and_then(Value::as_array).and_then(|a| a.first()).map(|item| (*f, item))).collect();
    if picks.is_empty() {
        return dialog_patch(values);
    }
    let mut hints: Vec<(&'static str, String)> = Vec::new();
    let items: Vec<&Value> = picks.iter().map(|(_, item)| *item).collect();
    let found = edit::picked(host, &items).unwrap_or_else(|_| items.iter().map(|_| Picked::Unreadable("the design could not be read".into())).collect());
    let mut gears: Vec<Gear> = Vec::new();
    for ((field, _), found) in picks.iter().zip(found) {
        match found {
            Picked::Gear { record, .. } => match gear_of(field, &record) {
                Ok(gear) => gears.push(gear),
                Err(why) => hints.push((field, capitalise(&why))),
            },
            Picked::NotAGear => hints.push((field, "Not a gear made by First Gear Maker: nothing was filled in".into())),
            Picked::Unreadable(why) => hints.push((field, format!("Nothing was filled in: {why}"))),
        }
    }
    let by = |f: &str| gears.iter().find(|g| g.field == f);
    let (a, mut b) = (by(PICKS[0]), by(PICKS[1]));
    let mut paired = if gears.is_empty() { None } else { pair_of(a, b) };
    if let (None, Some(g), true) = (paired, b, a.is_some()) {
        hints.push((g.field, format!("{} can't mesh with gear 1 in any pair this calculator has: only gear 1 was used", capitalise(&g.name))));
        b = None;
        paired = pair_of(a, b);
    }
    let props = last::properties(ENTRY).unwrap_or_default();
    let mut fill = Map::new();
    if let Some((pair, one, two)) = paired {
        let (wanted, notes) = fills(pair, one, two);
        let mut left_out = Vec::new();
        for (key, v) in wanted {
            // An integer field takes 25, not 25.0.
            let v = match (props.get(&key).and_then(|p| p["type"].as_str()), v.as_f64()) {
                (Some("integer"), Some(x)) if x.fract() == 0.0 && x >= 0.0 => json!(x as u64),
                _ => v,
            };
            if props.get(&key).is_some_and(|p| last::fits(p, &v)) {
                fill.insert(key, v);
            } else {
                left_out.push(key);
            }
        }
        for g in [a, b].into_iter().flatten() {
            hints.push((g.field, format!("Filled in from {}", g.name)));
        }
        let last_field = b.or(a).map_or(PICKS[0], |g| g.field);
        if !left_out.is_empty() {
            hints.push((last_field, format!("Outside this calculator's range, so not filled in: {}", left_out.join(", "))));
        }
        hints.extend(notes.into_iter().map(|note| (last_field, note)));
    }
    let mut reply = dialog_patch(&last::view(ENTRY, values, &fill));
    for (key, v) in fill {
        reply[key.as_str()] = json!({"value": v});
    }
    for field in PICKS {
        let text = hints.iter().filter(|(f, _)| *f == field).map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(". ");
        if text.is_empty() {
            continue;
        }
        // A hint is at most 1024 bytes of printable text.
        let mut text: String = text.chars().filter(|c| !c.is_control()).collect();
        while text.len() > 1000 {
            text.pop();
        }
        reply[field] = json!({"hint": text});
    }
    reply
}
