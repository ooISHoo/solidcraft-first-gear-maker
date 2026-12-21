//! The plugin's entries: each reads its parameters, works out the tooth geometry and plans the
//! gear as ordinary SolidCraft features (a fixed sketch, then extrude, sweep, loft, revolve or
//! coil). The plan makes a new gear (`plan`) or updates one (`edit`). Everything goes through
//! [`Host`], so the same code runs natively in tests.

use crate::involute::{internal_profile, BevelTooth, Dims, HalfProfile, Tooth, N_FILLET, N_FLANK};
use crate::center;
use crate::edit;
use crate::last;
use crate::placement;
use crate::plan::{made, make, Plan, Step, BODY};
use crate::presets::{self, Preset, Recommended};
use crate::sketch::{Frame, Plane, Sketch};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// Why an entry stopped.
#[derive(Debug)]
pub enum Fail {
    /// A parameter is wrong.
    Invalid { field: String, reason: String },
    /// The parameters are valid but give a gear this plugin can't build.
    Unsupported(String),
    /// A host call failed; the host keeps the original error.
    Host,
}

pub(crate) fn invalid(field: &str, reason: impl Into<String>) -> Fail {
    Fail::Invalid { field: field.into(), reason: reason.into() }
}

/// What the plugin needs from SolidCraft.
pub trait Host {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail>;
    fn progress(&mut self, fraction: f32, message: &str);
    fn log(&mut self, message: &str);
    /// Asks for the dialog of `entry`, filled with `params`, once this run has succeeded.
    /// Refused outside the app's window.
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Fail>;
    /// The plugin's per-user setting `key` (`user-storage@0.1`) as JSON text; `None` when there is
    /// none or it can't be read (the callers carry on without it).
    fn user_get(&mut self, _key: &str) -> Option<String> {
        None
    }
    /// Saves a per-user setting. Refused in the dialog hook; published only when the run succeeds.
    fn user_set(&mut self, _key: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }
}

/// The dialog hook of every entry that has one: the calculator's result rows (and the values of a
/// gear picked into it, [`center::dialog_hook`]), or the gear entries' presets, what editing a gear hides and, with "Start from: Last used", the values used
/// last. This is the hook as SolidCraft calls it; [`dialog`] is the same without saved values.
///
/// The settings are read only while `start_from` is `last` and no gear is edited. Scripts and MCP
/// get `defaults` for a key they leave out, so they never read anything (doc/08).
pub fn dialog_hook<H: Host>(host: &mut H, entry: &str, values: &Value) -> Value {
    if entry == center::ENTRY {
        // Reads the design only for a gear picked in Gear 1 or Gear 2.
        return center::dialog_hook(host, values);
    }
    let wanted = ENTRIES.contains(&entry) && !edited(values) && values.get(last::FIELD).and_then(Value::as_str) == Some(last::LAST);
    let saved = if wanted {
        // Unreadable or damaged settings are ignored: the dialog keeps its defaults.
        host.user_get(&last::key(entry)).and_then(|text| serde_json::from_str::<Value>(&text).ok())
    } else {
        None
    };
    dialog_with(entry, values, saved.as_ref())
}

/// The hook's reply without saved values (as with "Start from: Defaults").
pub fn dialog(entry: &str, values: &Value) -> Value {
    dialog_with(entry, values, None)
}

/// The hook's reply, given the saved values of the entry (`None`: nothing is filled in).
///
/// The preset part is worked out from the values as the dialog shows them once the saved
/// defaults apply ([`last::view`]), so a saved `preset` hides its fields and its hint uses the
/// saved module. Each field gets one patch: the saved `default` joins whatever else the reply says
/// about the field. While a gear is edited, `start_from` is hidden and nothing is filled in.
pub fn dialog_with(entry: &str, values: &Value, saved: Option<&Value>) -> Value {
    if entry == center::ENTRY {
        return center::dialog_patch(values);
    }
    let editing = ENTRIES.contains(&entry) && edited(values);
    let defaults = match saved {
        Some(saved) if !editing => last::saved_values(entry, saved),
        _ => Default::default(),
    };
    let mut reply = presets::dialog_patch(entry, &last::view(entry, values, &defaults));
    edit::patch_dialog(entry, values, &mut reply);
    for (key, value) in defaults {
        patch(&mut reply, &key, "default", value);
    }
    if editing {
        patch(&mut reply, last::FIELD, "visible", Value::Bool(false));
    }
    reply
}

/// Whether the values edit a gear (`gear` > 0).
fn edited(values: &Value) -> bool {
    values.get(edit::GEAR).and_then(Value::as_f64).is_some_and(|id| id > 0.0)
}

/// Sets one key of a field's patch, keeping the rest of it.
fn patch(reply: &mut Value, field: &str, key: &str, value: Value) {
    if !reply.is_object() {
        *reply = json!({});
    }
    let entry = &mut reply[field];
    if !entry.is_object() {
        *entry = json!({});
    }
    entry[key] = value;
}

/// Every gear entry name, as in plugin.json (there `edit::ENTRY` and then `CALCULATORS` follow).
pub const ENTRIES: [&str; 8] = ["spur", "helical", "herringbone", "internal", "rack", "bevel", "worm", "worm-wheel"];

/// The calculator entries: they compute from numbers and make no host call.
pub const CALCULATORS: [&str; 1] = [center::ENTRY];

pub fn execute<H: Host>(host: &mut H, entry: &str, params: &Value) -> Result<Value, Fail> {
    if !params.is_object() && !params.is_null() {
        return Err(invalid("params", "must be an object"));
    }
    if entry == center::ENTRY {
        return center::calculate(params);
    }
    if entry == edit::ENTRY {
        return edit::open(host);
    }
    let p = Params(params);
    let (preset, recommended) = read_preset(entry, params)?;
    last::read(params.get(last::FIELD)).map_err(|r| invalid(last::FIELD, r))?;
    // The record of the gear to edit, or `None` for a new gear.
    let id = p.int(edit::GEAR, 0, 0, u32::MAX)?;
    let keep = p.flag(edit::KEEP, true)?;
    let edited = if id > 0 { Some(edit::find(host, entry, params, id.into(), keep)?) } else { None };
    let placed = match &edited {
        Some(gear) if keep => gear.placement.clone(),
        _ => placement::read(host, params)?,
    };
    let plan = plan(entry, params, &placed.frame)?;
    let mut summary = plan.summary.clone();
    let (body, id) = if let Some(gear) = edited {
        summary["edited"] = json!(true);
        (gear.update(host, &plan, params, (!keep).then_some(&placed))?, Some(id.into()))
    } else {
        let gear = make(host, &plan)?;
        let id = edit::remember(host, entry, params, &placed, &plan.label, &gear)?;
        (gear.body, id)
    };
    let mut notes = plan.notes;
    match id {
        Some(id) => summary[edit::GEAR] = json!(id),
        None => notes.push(format!("This gear can't be edited later: {}", edit::NEWER)),
    }
    for n in &notes {
        host.log(n);
    }
    summary["body"] = json!(body);
    summary["notes"] = json!(notes);
    let round = |v: [f64; 3]| v.map(|x| mm(x) + 0.0);
    summary["placement"] = json!({
        "origin": round(placed.frame.o),
        "axis": round(placed.frame.w),
        "position_from": placed.position_from,
        "axis_from": placed.axis_from,
    });
    summary["preset"] = json!(preset.name());
    if let Some(rec) = &recommended {
        summary["recommended"] = rec.to_json(entry);
    }
    // For "Start from: Last used". Saved only when the run succeeds (SolidCraft drops the write of
    // a run that fails), and a gear is not lost for want of it.
    let kept = last::to_save(entry, params, recommended.as_ref());
    if let Err(e) = host.user_set(&last::key(entry), &kept.to_string()) {
        host.log(&format!("The values were not kept for Start from: {e}"));
    }
    Ok(summary)
}

/// The preset, and the values it recommends (worked out from the module).
fn read_preset(entry: &str, params: &Value) -> Result<(Preset, Option<Recommended>), Fail> {
    if !ENTRIES.contains(&entry) {
        return Err(invalid("entry", format!("there is no entry `{entry}`")));
    }
    let preset = Preset::read(params.get(presets::FIELD)).map_err(|r| invalid(presets::FIELD, r))?;
    let rec = match preset {
        Preset::Custom => None,
        _ => presets::recommended(preset, Params(params).num("module", 2.0, 0.05, 100.0)?),
    };
    Ok((preset, rec))
}

/// Works out a gear, without any host call. A recommended preset replaces the fields it governs,
/// whatever was sent for them.
pub fn plan(entry: &str, params: &Value, frame: &Frame) -> Result<Plan, Fail> {
    let mut adjusted = if params.is_null() { json!({}) } else { params.clone() };
    if let (_, Some(rec)) = read_preset(entry, params)? {
        for f in presets::governed(entry) {
            adjusted[*f] = json!(rec.get(f).unwrap());
        }
    }
    let p = Params(&adjusted);
    match entry {
        "spur" => cylindrical(frame, &p, Style::Straight, "Spur Gear"),
        "helical" => cylindrical(frame, &p, Style::Helical, "Helical Gear"),
        "herringbone" => cylindrical(frame, &p, Style::Herringbone, "Herringbone Gear"),
        "internal" => internal(frame, &p),
        "rack" => rack(frame, &p),
        "bevel" => bevel(frame, &p),
        "worm" => worm(frame, &p),
        _ => worm_wheel(frame, &p),
    }
}

// ---------------------------------------------------------------------------------------------
// Parameters

struct Params<'a>(&'a Value);

impl Params<'_> {
    fn num(&self, key: &str, default: f64, min: f64, max: f64) -> Result<f64, Fail> {
        let v = match self.0.get(key) {
            None | Some(Value::Null) => default,
            Some(v) => v.as_f64().ok_or_else(|| invalid(key, "must be a number"))?,
        };
        if !v.is_finite() || v < min || v > max {
            return Err(invalid(key, format!("must be between {min} and {max} (got {v})")));
        }
        Ok(v)
    }
    fn int(&self, key: &str, default: u32, min: u32, max: u32) -> Result<u32, Fail> {
        let v = self.num(key, default as f64, min as f64, max as f64)?;
        if v.fract() != 0.0 {
            return Err(invalid(key, "must be a whole number"));
        }
        Ok(v as u32)
    }
    fn flag(&self, key: &str, default: bool) -> Result<bool, Fail> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v.as_bool().ok_or_else(|| invalid(key, "must be true or false")),
        }
    }
    fn choice<'c>(&self, key: &str, choices: &[&'c str]) -> Result<&'c str, Fail> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(choices[0]),
            Some(v) => {
                let s = v.as_str().ok_or_else(|| invalid(key, "must be text"))?;
                choices.iter().copied().find(|c| *c == s).ok_or_else(|| invalid(key, format!("must be one of {}", choices.join(" / "))))
            }
        }
    }
    /// +1 for a right-hand helix, -1 for a left-hand one.
    fn hand(&self) -> Result<f64, Fail> {
        Ok(if self.choice("hand", &["right", "left"])? == "right" { 1.0 } else { -1.0 })
    }
}

fn mm(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

fn fmt(v: f64) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

// ---------------------------------------------------------------------------------------------
// Steps that several gears share

/// A straight path up the Z axis from `z0` to `z1`, as a sketch on the XZ plane.
fn axis_path(name: String, z0: f64, z1: f64) -> (Sketch, String) {
    let mut s = Sketch::new(name, Plane::Axial(0.0));
    let id = s.line((0.0, z0), (0.0, z1));
    (s, id)
}

const TOOTH: &str = "Computing the tooth profile";

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Straight,
    Helical,
    Herringbone,
}

/// The steps of a prismatic or twisted body from a section drawn by `draw(sketch, turn)`: `turn`
/// is how far the section is turned about Z (radians, counter-clockwise from above). `twist` is
/// the turn over the whole `width`, positive for a right-hand helix.
fn section_steps(frame: &Frame, label: &str, style: Style, width: f64, twist: f64, draw: &dyn Fn(&mut Sketch, f64)) -> Vec<Step> {
    let section = |name: &str, plane: Plane, turn: f64| {
        let mut s = Sketch::new(format!("{label} {name}"), plane);
        draw(&mut s, turn);
        s.feature(frame)
    };
    let degrees = |turn: f64| format!("{:.9} deg", turn.to_degrees());
    match style {
        Style::Straight => vec![
            Step::sketch("profile sketch", section("Profile", Plane::Xy, 0.0)).progress(0.05, TOOTH),
            Step::solid("extrude", "solid.extrude", json!({"sketch": made("profile sketch"), "distance": width, "operation": "new", "name": label}))
                .progress(0.3, "Extruding"),
        ],
        Style::Helical => {
            let (path, line) = axis_path(format!("{label} Axis"), 0.0, width);
            vec![
                Step::sketch("profile sketch", section("Profile", Plane::Xy, 0.0)).progress(0.05, TOOTH),
                Step::sketch("path sketch", path.feature(frame)),
                Step::solid(
                    "sweep",
                    "solid.sweep",
                    json!({"sketch": made("profile sketch"), "path_sketch": made("path sketch"), "path": [line],
                           "twist": degrees(twist), "operation": "new", "name": label}),
                )
                .progress(0.3, "Sweeping with twist"),
            ]
        }
        Style::Herringbone => {
            let (half, turn) = (width / 2.0, twist / 2.0);
            let (lower, lower_line) = axis_path(format!("{label} Axis A"), 0.0, half);
            let (upper, upper_line) = axis_path(format!("{label} Axis B"), half, width);
            vec![
                Step::sketch("lower profile sketch", section("Profile", Plane::Xy, 0.0)).progress(0.05, TOOTH),
                Step::sketch("lower path sketch", lower.feature(frame)),
                Step::solid(
                    "lower sweep",
                    "solid.sweep",
                    json!({"sketch": made("lower profile sketch"), "path_sketch": made("lower path sketch"), "path": [lower_line],
                           "twist": degrees(turn), "operation": "new", "name": format!("{label} A")}),
                )
                .progress(0.2, "Sweeping the lower half"),
                // The upper half starts from the section as the lower half left it, and turns back.
                Step::sketch("upper profile sketch", section("Profile B", Plane::XyAt(half), turn)),
                Step::sketch("upper path sketch", upper.feature(frame)),
                Step::solid(
                    "upper sweep",
                    "solid.sweep",
                    json!({"sketch": made("upper profile sketch"), "path_sketch": made("upper path sketch"), "path": [upper_line],
                           "twist": degrees(-turn), "operation": "join", "targets": [BODY], "name": format!("{label} B")}),
                )
                .progress(0.55, "Sweeping and joining the upper half"),
            ]
        }
    }
}

/// Keyway sizes of JIS B 1301 / ISO 773 for a hub: `(width, depth t2)` for a shaft diameter.
fn keyway_size(d: f64) -> Option<(f64, f64)> {
    const TABLE: [(f64, f64, f64); 15] = [
        (8.0, 2.0, 1.0),
        (10.0, 3.0, 1.4),
        (12.0, 4.0, 1.8),
        (17.0, 5.0, 2.3),
        (22.0, 6.0, 2.8),
        (30.0, 8.0, 3.3),
        (38.0, 10.0, 3.3),
        (44.0, 12.0, 3.3),
        (50.0, 14.0, 3.8),
        (58.0, 16.0, 4.3),
        (65.0, 18.0, 4.4),
        (75.0, 20.0, 4.9),
        (85.0, 22.0, 5.4),
        (95.0, 25.0, 5.4),
        (110.0, 28.0, 6.4),
    ];
    if d < 6.0 {
        return None;
    }
    TABLE.iter().find(|(upto, _, _)| d <= *upto).map(|&(_, b, t2)| (b, t2))
}

struct Bore {
    diameter: f64,
    keyway: Option<(f64, f64)>,
}

impl Bore {
    /// Reads `bore` and `keyway`, and checks they fit inside `r_limit` (the root circle, or
    /// whatever else the bore must stay inside) with `margin` to spare.
    fn read(p: &Params, r_limit: f64, margin: f64, allow_keyway: bool) -> Result<Bore, Fail> {
        let diameter = p.num("bore", 0.0, 0.0, 1.0e4)?;
        let mut keyway = None;
        if allow_keyway && diameter > 0.0 && p.flag("keyway", false)? {
            keyway = Some(keyway_size(diameter).ok_or_else(|| invalid("keyway", "a keyway needs a bore diameter of 6 to 110 mm"))?);
        }
        let reach = diameter / 2.0 + keyway.map_or(0.0, |k| k.1);
        if diameter > 0.0 && reach > r_limit - margin {
            return Err(invalid("bore", format!("the bore is too large (use {} mm or less)", fmt(2.0 * (r_limit - margin - keyway.map_or(0.0, |k| k.1)).max(0.0)))));
        }
        Ok(Bore { diameter, keyway })
    }

    fn draw(&self, s: &mut Sketch) {
        if self.diameter > 0.0 {
            s.circle((0.0, 0.0), self.diameter / 2.0);
        }
    }

    /// The steps that cut the keyway, if there is one, along +Y through a body that stands on
    /// the XY plane.
    fn keyway_steps(&self, frame: &Frame, label: &str) -> Vec<Step> {
        let Some((w, t2)) = self.keyway else { return Vec::new() };
        let top = self.diameter / 2.0 + t2;
        let mut s = Sketch::new(format!("{label} Keyway Sketch"), Plane::Xy);
        s.polygon(&[(-w / 2.0, 0.0), (w / 2.0, 0.0), (w / 2.0, top), (-w / 2.0, top)]);
        let cut = json!({"sketch": made("keyway sketch"), "through_all": true, "operation": "cut", "targets": [BODY], "name": format!("{label} Keyway")});
        vec![
            Step::sketch("keyway sketch", s.feature(frame)),
            Step::solid("keyway cut", "solid.extrude", cut).progress(0.85, "Cutting the keyway"),
        ]
    }

    fn summary(&self, out: &mut Value) {
        if self.diameter > 0.0 {
            out["bore_diameter"] = json!(self.diameter);
        }
        if let Some((w, t2)) = self.keyway {
            out["keyway"] = json!({"width": w, "hub_depth": t2});
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Spur, helical and herringbone gears

/// The transverse section of a cylindrical gear and its twist.
struct Transverse {
    tooth: Tooth,
    /// Helix angle on the pitch cylinder, radians (0 for a spur gear).
    beta: f64,
    /// Normal module.
    mn: f64,
}

fn read_tooth(p: &Params, style: Style) -> Result<Transverse, Fail> {
    let mn = p.num("module", 2.0, 0.05, 100.0)?;
    let z = p.int("teeth", 20, 4, 200)?;
    let alpha_n = p.num("pressure_angle", 20.0, 10.0, 35.0)?.to_radians();
    let beta = if style == Style::Straight { 0.0 } else { p.num("helix_angle", 20.0, 0.0, 50.0)?.to_radians() };
    let cb = beta.cos();
    Ok(Transverse {
        tooth: Tooth {
            m: mn / cb,
            z,
            alpha: (alpha_n.tan() / cb).atan(),
            x: p.num("profile_shift", 0.0, -1.0, 1.5)? * cb,
            ha: p.num("addendum", 1.0, 0.3, 2.0)? * cb,
            hf: p.num("dedendum", 1.25, 0.3, 2.5)? * cb,
            rho: p.num("root_fillet", 0.38, 0.0, 0.6)? * cb,
            backlash: p.num("backlash", 0.0, 0.0, 5.0)?,
        },
        beta,
        mn,
    })
}

fn tooth_profile(t: &Tooth) -> Result<(HalfProfile, Dims), Fail> {
    t.profile(N_FILLET, N_FLANK).map_err(Fail::Unsupported)
}

fn cylindrical(frame: &Frame, p: &Params, style: Style, kind: &str) -> Result<Plan, Fail> {
    let tr = read_tooth(p, style)?;
    let width = p.num("width", 10.0, 0.1, 5000.0)?;
    let hand = if style == Style::Straight { 1.0 } else { p.hand()? };
    if style != Style::Straight && tr.beta < 0.5f64.to_radians() {
        return Err(invalid("helix_angle", "the helix angle must be at least 0.5 deg (use the spur gear for 0)"));
    }
    let (half, dims) = tooth_profile(&tr.tooth)?;
    let bore = Bore::read(p, dims.rf, 0.75 * tr.mn, true)?;
    let z = tr.tooth.z;
    let label = format!("{kind} m{} z{z}", fmt(tr.mn));
    // Over the whole width the section turns by this much; a herringbone turns half of it and back.
    let twist = hand * width * tr.beta.tan() / dims.r;
    // A tooth centred on +X.
    let phi0 = -PI / z as f64;
    let mut steps = section_steps(frame, &label, style, width, twist, &|s, turn| {
        s.gear_outline(&half, z, phi0 + turn, 1.0);
        bore.draw(s);
    });
    steps.extend(bore.keyway_steps(frame, &label));
    let mut out = json!({
        "type": kind,
        "module": tr.mn,
        "teeth": z,
        "pitch_diameter": mm(2.0 * dims.r),
        "base_diameter": mm(2.0 * dims.rb),
        "tip_diameter": mm(2.0 * dims.ra),
        "root_diameter": mm(2.0 * dims.rf),
        "width": width,
        "undercut": dims.undercut,
    });
    if style != Style::Straight {
        out["transverse_module"] = json!(mm(tr.tooth.m));
        out["helix_angle_deg"] = json!(mm(tr.beta.to_degrees()));
        out["hand"] = json!(if hand > 0.0 { "right" } else { "left" });
        out["lead"] = json!(mm(2.0 * PI * dims.r / tr.beta.tan()));
    }
    bore.summary(&mut out);
    Ok(Plan { label, steps, summary: out, notes: dims.notes })
}

// ---------------------------------------------------------------------------------------------
// Internal (ring) gear

fn internal(frame: &Frame, p: &Params) -> Result<Plan, Fail> {
    let style = match p.choice("tooth_style", &["straight", "helical", "herringbone"])? {
        "helical" => Style::Helical,
        "herringbone" => Style::Herringbone,
        _ => Style::Straight,
    };
    let mn = p.num("module", 2.0, 0.05, 100.0)?;
    let z = p.int("teeth", 40, 12, 200)?;
    let alpha_n = p.num("pressure_angle", 20.0, 10.0, 35.0)?.to_radians();
    let beta = if style == Style::Straight { 0.0 } else { p.num("helix_angle", 20.0, 0.5, 50.0)?.to_radians() };
    let hand = if style == Style::Straight { 1.0 } else { p.hand()? };
    let width = p.num("width", 10.0, 0.1, 5000.0)?;
    let rim = p.num("rim", 5.0, 0.2, 5000.0)?;
    let x = p.num("profile_shift", 0.0, -1.0, 1.5)?;
    let backlash = p.num("backlash", 0.0, 0.0, 5.0)?;
    let ha = p.num("addendum", 1.0, 0.3, 2.0)?;
    let hf = p.num("dedendum", 1.25, 0.3, 2.5)?;

    let cb = beta.cos();
    let (mt, alpha_t) = (mn / cb, (alpha_n.tan() / cb).atan());
    let r = mt * z as f64 / 2.0;
    let rb = r * alpha_t.cos();
    let mut notes = Vec::new();
    // An internal gear's teeth point inwards: the tip circle is the small one.
    let mut r_tip = r - (ha - x) * mn;
    let r_root = r + (hf + x) * mn;
    let r_tip_min = rb + 0.02 * mn;
    if r_tip < r_tip_min {
        r_tip = r_tip_min;
        notes.push(format!("The tip circle was below the base circle, so the tip diameter was widened to {} mm", fmt(2.0 * r_tip)));
    }
    let space = mt * (PI / 2.0 + 2.0 * x * cb * alpha_t.tan()) + backlash;
    let half = internal_profile(mt, z, alpha_t, space, r_tip, r_root, N_FLANK).map_err(Fail::Unsupported)?;
    let r_out = r_root + rim;
    let label = format!("Internal Gear m{} z{z}", fmt(mn));
    let twist = hand * width * beta.tan() / r;
    // A tooth space centred on +X, where a planet's tooth on its +X side fits.
    let phi0 = -PI / z as f64;
    let steps = section_steps(frame, &label, style, width, twist, &|s, turn| {
        s.gear_outline(&half, z, phi0 + turn, 1.0);
        s.circle((0.0, 0.0), r_out);
    });
    let mut out = json!({
        "type": "Internal Gear",
        "module": mn,
        "teeth": z,
        "pitch_diameter": mm(2.0 * r),
        "base_diameter": mm(2.0 * rb),
        "tip_diameter": mm(2.0 * r_tip),
        "root_diameter": mm(2.0 * r_root),
        "outer_diameter": mm(2.0 * r_out),
        "width": width,
    });
    if style != Style::Straight {
        out["helix_angle_deg"] = json!(mm(beta.to_degrees()));
        out["hand"] = json!(if hand > 0.0 { "right" } else { "left" });
    }
    Ok(Plan { label, steps, summary: out, notes: notes })
}

// ---------------------------------------------------------------------------------------------
// Rack

fn rack(frame: &Frame, p: &Params) -> Result<Plan, Fail> {
    let mn = p.num("module", 2.0, 0.05, 100.0)?;
    let n = p.int("teeth", 10, 1, 500)?;
    let width = p.num("width", 10.0, 0.1, 5000.0)?;
    let base = p.num("base_height", 5.0, 0.1, 5000.0)?;
    let alpha_n = p.num("pressure_angle", 20.0, 10.0, 35.0)?.to_radians();
    let beta = p.num("helix_angle", 0.0, 0.0, 50.0)?.to_radians();
    let hand = p.hand()?;
    let backlash = p.num("backlash", 0.0, 0.0, 5.0)?;
    let ha = p.num("addendum", 1.0, 0.3, 2.0)? * mn;
    let hf = p.num("dedendum", 1.25, 0.3, 2.5)? * mn;
    let mut rho = p.num("root_fillet", 0.38, 0.0, 0.6)? * mn;

    // The section square to the rack's width (the transverse plane).
    let cb = beta.cos();
    let pitch = PI * mn / cb;
    let al = (alpha_n.tan() / cb).atan();
    let half_thick = pitch / 4.0 - backlash / 2.0;
    let w_tip = half_thick - ha * al.tan();
    let w_root = half_thick + hf * al.tan();
    if w_tip < 0.02 * mn {
        return Err(Fail::Unsupported("the teeth come to a point (reduce the pressure angle or the addendum)".into()));
    }
    let land = pitch / 2.0 - w_root;
    if land < 0.0 {
        return Err(Fail::Unsupported("there is no room for the root (reduce the pressure angle or the dedendum)".into()));
    }
    // The fillet's tangent length along the root line and along the flank.
    let k = (PI / 4.0 - al / 2.0).tan();
    let mut notes = Vec::new();
    if rho * k > land {
        rho = land / k;
        notes.push(format!("The root fillet radius was limited to {} mm", fmt(rho)));
    }
    let t = rho * k;
    let (z_root, z_pitch) = (base, base + hf);
    let z_tip = z_pitch + ha;
    let length = n as f64 * pitch;
    let label = format!("Rack m{} z{n}", fmt(mn));

    // Sketch x is world X (along the rack), sketch y is world Z (teeth up).
    let mut s = Sketch::new(format!("{label} Profile"), Plane::Axial(0.0));
    s.line((length, 0.0), (0.0, 0.0));
    s.line((0.0, 0.0), (0.0, z_root));
    let mut at = (0.0, z_root);
    for i in 0..n {
        let c = (i as f64 + 0.5) * pitch;
        let root_l = (c - w_root - t, z_root);
        let flank_l = (c - w_root + t * al.sin(), z_root + t * al.cos());
        let tip_l = (c - w_tip, z_tip);
        let tip_r = (c + w_tip, z_tip);
        let flank_r = (c + w_root - t * al.sin(), z_root + t * al.cos());
        let root_r = (c + w_root + t, z_root);
        s.fit(&[at, root_l]);
        if t > 1e-6 {
            s.arc((root_l.0, z_root + rho), root_l, flank_l);
        }
        s.line(flank_l, tip_l);
        s.line(tip_l, tip_r);
        s.line(tip_r, flank_r);
        if t > 1e-6 {
            s.arc((root_r.0, z_root + rho), flank_r, root_r);
        }
        at = root_r;
    }
    s.fit(&[at, (length, z_root)]);
    s.line((length, z_root), (length, 0.0));
    let mut steps = vec![Step::sketch("profile sketch", s.feature(frame))];
    if beta < 1e-9 {
        // The sketch plane's normal is -Y: `negative` runs the rack over 0 <= y <= width.
        let args = json!({"sketch": made("profile sketch"), "distance": width, "direction": "negative", "operation": "new", "name": label});
        steps.push(Step::solid("extrude", "solid.extrude", args).progress(0.3, "Building the rack"));
    } else {
        // A right-hand rack's teeth run towards +X as they go towards +Y.
        let mut path = Sketch::new(format!("{label} Path"), Plane::Xy);
        let line = path.line((0.0, 0.0), (hand * width * beta.tan(), width));
        let args = json!({"sketch": made("profile sketch"), "path_sketch": made("path sketch"), "path": [line],
                          "orientation": "parallel", "operation": "new", "name": label});
        steps.push(Step::sketch("path sketch", path.feature(frame)).progress(0.3, "Building the rack"));
        steps.push(Step::solid("sweep", "solid.sweep", args));
    }
    let mut out = json!({
        "type": "Rack",
        "module": mn,
        "teeth": n,
        "pitch": mm(pitch),
        "length": mm(length),
        "pitch_line_height": mm(z_pitch),
        "total_height": mm(z_tip),
        "width": width,
    });
    if beta > 1e-9 {
        out["helix_angle_deg"] = json!(mm(beta.to_degrees()));
        out["hand"] = json!(if hand > 0.0 { "right" } else { "left" });
    }
    Ok(Plan { label, steps, summary: out, notes: notes })
}

// ---------------------------------------------------------------------------------------------
// Straight bevel gear

fn bevel(frame: &Frame, p: &Params) -> Result<Plan, Fail> {
    let m = p.num("module", 2.0, 0.05, 100.0)?;
    let z = p.int("teeth", 20, 6, 200)?;
    let z_mate = p.int("mate_teeth", 20, 6, 400)?;
    let sigma = p.num("shaft_angle", 90.0, 30.0, 150.0)?.to_radians();
    let alpha = p.num("pressure_angle", 20.0, 10.0, 35.0)?.to_radians();
    let backlash = p.num("backlash", 0.0, 0.0, 5.0)?;
    let ha = p.num("addendum", 1.0, 0.3, 2.0)? * m;
    let hf = p.num("dedendum", 1.25, 0.3, 2.5)? * m;
    let web = p.num("back_thickness", 0.0, 0.0, 5000.0)?;

    let denom = z_mate as f64 / z as f64 + sigma.cos();
    if denom <= 1e-6 {
        return Err(invalid("shaft_angle", "with this tooth ratio and shaft angle the pitch cone angle is 90 deg or more"));
    }
    // Pitch cone angle and outer cone distance.
    let delta = (sigma.sin() / denom).atan();
    let cone = m * z as f64 / (2.0 * delta.sin());
    let mut width = p.num("width", 0.0, 0.0, 5000.0)?;
    if width == 0.0 {
        width = (cone / 3.0).min(10.0 * m);
    }
    if width > cone / 2.0 {
        return Err(invalid("width", format!("the face width must be at most half the cone distance ({} mm)", fmt(cone / 2.0))));
    }
    let web = if web == 0.0 { 1.5 * m } else { web };
    let r_pitch = m * z as f64 / 2.0;
    let tooth = BevelTooth {
        z,
        delta,
        delta_b: (delta.sin() * alpha.cos()).asin(),
        delta_a: delta + (ha / cone).atan(),
        delta_f: delta - (hf / cone).atan(),
        half_pitch_angle: PI / (2.0 * z as f64) - backlash / (4.0 * r_pitch),
    };
    if tooth.delta_f <= 1f64.to_radians() || tooth.delta_a >= 88f64.to_radians() {
        return Err(Fail::Unsupported("the cone angles of this bevel gear are not possible (check the tooth counts and the shaft angle)".into()));
    }
    let half = tooth.unit_profile(N_FLANK).map_err(Fail::Unsupported)?;

    // Work in (rho, h): radius, and distance from the apex along the axis. A point at cone
    // distance `c` on the pitch cone, moved `off` outwards square to the pitch cone:
    let pt = |c: f64, off: f64| (c * delta.sin() + off * delta.cos(), c * delta.cos() - off * delta.sin());
    let inner = cone - width;
    let k = inner / cone;
    // The gear's corners in the axial section. Where the blank only has to contain the teeth it
    // is drawn larger than them (`spare`), and its corners are kept off the tooth cones: a face
    // or an edge of the blank lying exactly on a tooth surface makes the boolean fail.
    let spare = 0.5 * m;
    let toe_tip = pt(inner, ha * k);
    let heel_tip = pt(cone, ha);
    let toe_out = pt(inner, ha * k + spare);
    let heel_out = pt(cone, ha + spare);
    // The front and back cones run on past the tooth roots into the body.
    let front = pt(inner, -(hf + 0.5 * m) * k);
    let back = pt(cone, -hf - web);
    if back.0 <= 0.2 * m || front.0 <= 0.2 * m {
        return Err(invalid("back_thickness", "the back thickness is too large"));
    }
    // The gear stands on its back face: world z = h_back - h, apex up.
    let h_back = back.1;
    let bore = Bore::read(p, front.0.min(back.0), 0.5 * m, true)?;
    let label = format!("Bevel Gear m{} z{z}", fmt(m));

    // The teeth: every section square to the axis is the same outline, scaled by its distance
    // from the apex. Loft two of them, a little beyond the gear at both ends.
    let h_small = toe_out.1 - 0.25 * m;
    let h_large = h_back + 0.5 * m;
    if h_small <= 0.1 * m {
        return Err(Fail::Unsupported("the face width reaches too close to the cone apex".into()));
    }
    let phi0 = -PI / z as f64;
    let section = |name: &str, h: f64| {
        let mut s = Sketch::new(format!("{label} {name}"), Plane::XyAt(h_back - h));
        s.gear_outline(&half, z, phi0, h);
        s.feature(frame)
    };
    let loft = json!({"sections": [{"sketch": made("toe sketch")}, {"sketch": made("heel sketch")}], "operation": "new", "name": format!("{label} Teeth")});

    // The blank: front cone, back cone, flat front and back faces, and the bore.
    let rb = bore.diameter / 2.0;
    let zw = |q: (f64, f64)| (q.0, h_back - q.1);
    let mut blank = Sketch::new(format!("{label} Blank"), Plane::Axial(0.0));
    blank.polygon(&[(rb, zw(front).1), zw(front), zw(toe_out), zw(heel_out), zw(back), (rb, 0.0)]);
    let axis = if frame.is_world() { json!("Z") } else { json!({"origin": frame.o, "dir": frame.w}) };
    let cut = json!({"sketch": made("blank sketch"), "axis": axis, "operation": "intersect", "targets": [BODY], "name": label});
    let mut steps = vec![
        Step::sketch("toe sketch", section("Section Toe", h_small)).progress(0.05, TOOTH),
        Step::sketch("heel sketch", section("Section Heel", h_large)),
        Step::solid("loft", "solid.loft", loft).progress(0.25, "Lofting the teeth"),
        Step::sketch("blank sketch", blank.feature(frame)),
        Step::solid("revolve", "solid.revolve", cut).progress(0.6, "Cutting to the blank"),
    ];
    steps.extend(bore.keyway_steps(frame, &label));

    let mut out = json!({
        "type": "Bevel Gear",
        "module": m,
        "teeth": z,
        "mate_teeth": z_mate,
        "shaft_angle_deg": mm(sigma.to_degrees()),
        "pitch_cone_angle_deg": mm(delta.to_degrees()),
        "cone_distance": mm(cone),
        "pitch_diameter": mm(2.0 * r_pitch),
        "tip_diameter": mm(2.0 * heel_tip.0),
        "width": mm(width),
        "apex_height": mm(h_back),
        "height": mm(h_back - toe_tip.1),
    });
    bore.summary(&mut out);
    Ok(Plan { label, steps, summary: out, notes: Vec::new() })
}

// ---------------------------------------------------------------------------------------------
// Worm and worm wheel

struct WormPair {
    /// Axial module of the worm = transverse module of the wheel.
    mx: f64,
    starts: u32,
    /// Diameter factor: worm pitch diameter / module.
    q: f64,
    /// Pressure angle in the worm's axial section.
    alpha: f64,
    hand: f64,
    backlash: f64,
}

impl WormPair {
    fn read(p: &Params) -> Result<WormPair, Fail> {
        Ok(WormPair {
            mx: p.num("module", 2.0, 0.05, 100.0)?,
            starts: p.int("starts", 1, 1, 8)?,
            q: p.num("diameter_factor", 10.0, 4.0, 40.0)?,
            alpha: p.num("pressure_angle", 20.0, 10.0, 30.0)?.to_radians(),
            hand: p.hand()?,
            backlash: p.num("backlash", 0.0, 0.0, 5.0)?,
        })
    }
    fn pitch_radius(&self) -> f64 {
        self.q * self.mx / 2.0
    }
    fn lead(&self) -> f64 {
        PI * self.mx * self.starts as f64
    }
    fn lead_angle(&self) -> f64 {
        (self.starts as f64 / self.q).atan()
    }
}

const WORM_HA: f64 = 1.0;
const WORM_HF: f64 = 1.2;

fn worm(frame: &Frame, p: &Params) -> Result<Plan, Fail> {
    let w = WormPair::read(p)?;
    let length = p.num("length", 40.0, 0.5, 5000.0)?;
    let mx = w.mx;
    let r1 = w.pitch_radius();
    let (ra, rf) = (r1 + WORM_HA * mx, r1 - WORM_HF * mx);
    if rf <= 0.3 * mx {
        return Err(invalid("diameter_factor", "the diameter factor is too small"));
    }
    let bore = Bore::read(p, rf, 0.75 * mx, false)?;
    // Half the thread's thickness along the axis at a radius: a straight-sided (ZA) thread.
    let half_thick = |rad: f64| PI * mx / 4.0 - w.backlash / 2.0 - (rad - r1) * w.alpha.tan();
    if half_thick(ra) < 0.02 * mx {
        return Err(Fail::Unsupported("the thread comes to a point (reduce the pressure angle)".into()));
    }
    let px = PI * mx;
    if half_thick(rf) > px / 2.0 {
        return Err(Fail::Unsupported("no thread groove is left (reduce the pressure angle)".into()));
    }
    let lead = w.lead();
    // The thread starts and ends a little inside the shaft's ends.
    let z0 = half_thick(rf) + 0.25 * mx;
    let turns = (length - 2.0 * z0) / lead;
    if turns < 0.25 {
        return Err(invalid("length", format!("the length is too short (use {} mm or more)", fmt(2.0 * z0 + 0.25 * lead))));
    }
    if turns > 200.0 {
        return Err(invalid("length", "too many turns (200 at most)"));
    }
    let label = format!("Worm m{} z{}", fmt(mx), w.starts);

    let mut core = Sketch::new(format!("{label} Core"), Plane::Xy);
    core.circle((0.0, 0.0), rf);
    bore.draw(&mut core);
    let shaft = json!({"sketch": made("core sketch"), "distance": length, "operation": "new", "name": format!("{label} Core")});
    let mut steps = vec![
        Step::sketch("core sketch", core.feature(frame)).progress(0.05, "Building the shaft"),
        Step::solid("core extrude", "solid.extrude", shaft),
    ];

    // One coil per start, each from the thread's axial section on its own plane through the axis.
    let overlap = (0.2 * mx).min(0.5 * (rf - bore.diameter / 2.0));
    for k in 0..w.starts {
        let angle = 2.0 * PI * k as f64 / w.starts as f64;
        let mut s = Sketch::new(format!("{label} Thread Section {}", k + 1), Plane::Axial(angle));
        let (tr, ta) = (half_thick(rf), half_thick(ra));
        s.polygon(&[(rf - overlap, z0 - tr), (rf, z0 - tr), (ra, z0 - ta), (ra, z0 + ta), (rf, z0 + tr), (rf - overlap, z0 + tr)]);
        let (sketch, n) = (format!("thread {} sketch", k + 1), k + 1);
        // The section is drawn on a plane through the gear's axis, which is that sketch's y axis.
        let coil = json!({"sketch": made(&sketch), "revolutions": turns, "pitch": lead, "axis": {"type": "sketch_axis", "axis": "y"},
                          "clockwise": w.hand < 0.0, "operation": "join", "targets": [BODY], "name": format!("{label} Thread {n}")});
        steps.push(Step::sketch(sketch, s.feature(frame)));
        steps.push(
            Step::solid(format!("thread {n} coil"), "solid.coil", coil)
                .progress(0.2 + 0.7 * k as f32 / w.starts as f32, format!("Thread {n} of {}", w.starts)),
        );
    }
    let mut out = json!({
        "type": "Worm",
        "module": mx,
        "starts": w.starts,
        "pitch_diameter": mm(2.0 * r1),
        "tip_diameter": mm(2.0 * ra),
        "root_diameter": mm(2.0 * rf),
        "axial_pitch": mm(px),
        "lead": mm(lead),
        "lead_angle_deg": mm(w.lead_angle().to_degrees()),
        "hand": if w.hand > 0.0 { "right" } else { "left" },
        "length": length,
        "turns": mm(turns),
    });
    bore.summary(&mut out);
    Ok(Plan { label, steps, summary: out, notes: Vec::new() })
}

fn worm_wheel(frame: &Frame, p: &Params) -> Result<Plan, Fail> {
    let w = WormPair::read(p)?;
    let z = p.int("teeth", 30, 8, 200)?;
    let width = p.num("width", 12.0, 0.1, 5000.0)?;
    let gamma = w.lead_angle();
    if gamma > 45f64.to_radians() {
        return Err(invalid("starts", "the lead angle is over 45 deg (use fewer starts or a larger diameter factor)"));
    }
    // In its own transverse plane the wheel is an involute gear of the worm's axial module and
    // pressure angle, with teeth at the worm's lead angle. This is the simple helical form of a
    // worm wheel: no throat, point contact.
    let tooth = Tooth { m: w.mx, z, alpha: w.alpha, x: 0.0, ha: WORM_HA, hf: WORM_HF, rho: 0.3, backlash: w.backlash };
    let (half, dims) = tooth_profile(&tooth)?;
    let bore = Bore::read(p, dims.rf, 0.75 * w.mx, true)?;
    let label = format!("Worm Wheel m{} z{z}", fmt(w.mx));
    // At a 90° shaft angle the wheel has the worm's hand.
    let twist = w.hand * width * gamma.tan() / dims.r;
    let phi0 = -PI / z as f64;
    let mut steps = section_steps(frame, &label, Style::Helical, width, twist, &|s, turn| {
        s.gear_outline(&half, z, phi0 + turn, 1.0);
        bore.draw(s);
    });
    steps.extend(bore.keyway_steps(frame, &label));
    let mut out = json!({
        "type": "Worm Wheel",
        "module": w.mx,
        "teeth": z,
        "starts": w.starts,
        "pitch_diameter": mm(2.0 * dims.r),
        "tip_diameter": mm(2.0 * dims.ra),
        "root_diameter": mm(2.0 * dims.rf),
        "helix_angle_deg": mm(gamma.to_degrees()),
        "hand": if w.hand > 0.0 { "right" } else { "left" },
        "center_distance": mm(w.pitch_radius() + dims.r),
        "ratio": mm(z as f64 / w.starts as f64),
        "width": width,
        "undercut": dims.undercut,
    });
    bore.summary(&mut out);
    Ok(Plan { label, steps, summary: out, notes: dims.notes })
}
