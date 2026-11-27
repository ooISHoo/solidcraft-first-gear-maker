//! "Recommended values": the clearance-related tooth fields worked out from the module.
//!
//! The entries call [`recommended`] to get the values they build with, and the dialog hook
//! ([`dialog_patch`]) calls the same function to show them, so the dialog and the gear agree.
//! The plugin is the source of truth: with a recommended preset the entries ignore whatever was
//! sent for the governed fields.
//!
//! The numbers in [`rule`] are STARTING VALUES, to be confirmed against the user's own standards
//! and print process (doc/07-recommended-values.md). Change them there and nowhere else.

use serde_json::{json, Map, Value};

/// The `preset` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// "Manual": the fields are used as entered (the default, and today's behaviour).
    Custom,
    /// "Machining (auto)" (field "Recommended values").
    Machining,
    /// "3D printing (auto)".
    Printing,
}

/// The parameter name, its values in dialog order, and the default.
pub const FIELD: &str = "preset";
pub const CHOICES: [&str; 3] = ["machining", "printing", "custom"];

impl Preset {
    /// Reads the `preset` parameter: absent or null is `custom`.
    pub fn read(v: Option<&Value>) -> Result<Preset, String> {
        match v {
            None | Some(Value::Null) => Ok(Preset::Custom),
            Some(Value::String(s)) => match s.as_str() {
                "custom" => Ok(Preset::Custom),
                "machining" => Ok(Preset::Machining),
                "printing" => Ok(Preset::Printing),
                _ => Err(format!("must be one of {} (got `{s}`)", CHOICES.join(" / "))),
            },
            Some(_) => Err("must be text".into()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Custom => "custom",
            Preset::Machining => "machining",
            Preset::Printing => "printing",
        }
    }

    /// The words used in hints: "recommended for machining".
    fn purpose(self) -> &'static str {
        match self {
            Preset::Custom => "entered by hand",
            Preset::Machining => "recommended for machining",
            Preset::Printing => "recommended for 3D printing",
        }
    }
}

/// One preset's rule. Lengths are in mm; coefficients are multiples of the module.
struct Rule {
    /// Backlash = max(`backlash_min`, `backlash_per_module` x module).
    backlash_per_module: f64,
    backlash_min: f64,
    addendum: f64,
    dedendum: f64,
    root_fillet: f64,
}

// ---- The starting values (doc/07-recommended-values.md). ---------------------------------------
fn rule(preset: Preset) -> Option<Rule> {
    match preset {
        Preset::Custom => None,
        Preset::Machining => Some(Rule { backlash_per_module: 0.04, backlash_min: 0.0, addendum: 1.0, dedendum: 1.25, root_fillet: 0.38 }),
        Preset::Printing => Some(Rule { backlash_per_module: 0.04, backlash_min: 0.15, addendum: 1.0, dedendum: 1.35, root_fillet: 0.38 }),
    }
}
// -------------------------------------------------------------------------------------------------

/// The values a preset gives for a module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recommended {
    /// mm, rounded to 0.001 mm.
    pub backlash: f64,
    pub addendum: f64,
    pub dedendum: f64,
    pub root_fillet: f64,
}

/// `None` for `custom`.
pub fn recommended(preset: Preset, module: f64) -> Option<Recommended> {
    let r = rule(preset)?;
    let backlash = round3((r.backlash_per_module * module).max(r.backlash_min));
    Some(Recommended { backlash, addendum: r.addendum, dedendum: r.dedendum, root_fillet: r.root_fillet })
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// The fields a preset governs in an entry, in dialog order.
pub fn governed(entry: &str) -> &'static [&'static str] {
    match entry {
        "spur" | "helical" | "herringbone" | "rack" => &["backlash", "addendum", "dedendum", "root_fillet"],
        "internal" | "bevel" => &["backlash", "addendum", "dedendum"],
        "worm" | "worm-wheel" => &["backlash"],
        _ => &[],
    }
}

impl Recommended {
    pub fn get(&self, field: &str) -> Option<f64> {
        match field {
            "backlash" => Some(self.backlash),
            "addendum" => Some(self.addendum),
            "dedendum" => Some(self.dedendum),
            "root_fillet" => Some(self.root_fillet),
            _ => None,
        }
    }

    /// The values used by an entry, as the result JSON reports them.
    pub fn to_json(&self, entry: &str) -> Value {
        let mut m = Map::new();
        for f in governed(entry) {
            m.insert((*f).into(), json!(self.get(f).unwrap()));
        }
        Value::Object(m)
    }
}

/// Number text without trailing zeros: 0.08, 1.25, 1.
fn num(v: f64) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// How one value in the `preset` hint is described: the value used, and for the backlash its rule.
fn describe(preset: Preset, field: &str, value: f64) -> String {
    let r = rule(preset).expect("a recommended preset");
    match field {
        "backlash" if r.backlash_min > 0.0 => {
            format!("backlash {} mm (the larger of {} mm and {} x module)", num(value), num(r.backlash_min), num(r.backlash_per_module))
        }
        "backlash" => format!("backlash {} mm ({} x module)", num(value), num(r.backlash_per_module)),
        "addendum" => format!("addendum {}", num(value)),
        "dedendum" => format!("dedendum {}", num(value)),
        _ => format!("root fillet {}", num(value)),
    }
}

/// The dialog hook's reply for an entry and the dialog's current values.
///
/// - A recommended preset: each governed field is hidden (`{"visible": false}`), and the hint on
///   `preset` lists the values in use: with the fields hidden it is the only place the dialog shows
///   them. Nothing is written into the fields, so nothing the user typed earlier can be shown as if
///   it were used.
/// - `custom`: the fields are shown again (`{"visible": true}`).
/// - Anything the hook can't read (an unknown entry or preset, a module out of range): `{}`, and
///   the run itself reports the error.
pub fn dialog_patch(entry: &str, values: &Value) -> Value {
    let fields = governed(entry);
    let Ok(preset) = Preset::read(values.get(FIELD)) else { return json!({}) };
    if fields.is_empty() {
        return json!({});
    }
    let mut out = Map::new();
    if preset == Preset::Custom {
        for f in fields {
            out.insert((*f).into(), json!({"visible": true}));
        }
        out.insert(FIELD.into(), json!({"hint": "Manual: the values entered in the fields are used"}));
        return Value::Object(out);
    }
    // The module as the entry reads it: absent is the default 2; out of range, nothing to show.
    let module = match values.get("module") {
        None | Some(Value::Null) => 2.0,
        Some(v) => match v.as_f64() {
            Some(m) if m.is_finite() && (0.05..=100.0).contains(&m) => m,
            _ => return json!({}),
        },
    };
    let rec = recommended(preset, module).expect("a recommended preset");
    let mut summary = Vec::new();
    for f in fields {
        out.insert((*f).into(), json!({"visible": false}));
        summary.push(describe(preset, f, rec.get(f).unwrap()));
    }
    out.insert(FIELD.into(), json!({"hint": format!("Using {} at module {}, {}", summary.join(", "), num(module), preset.purpose())}));
    Value::Object(out)
}