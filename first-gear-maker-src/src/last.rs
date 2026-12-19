//! "Start from": the gear dialogs can be filled with the values used last.
//!
//! - Saving ([`save`]): each gear entry, when its run succeeds (a new gear or an edit), keeps the
//!   values it was given in the user's settings (`user-storage@0.1`), one key per entry
//!   (`last.spur`), without the picks and the editing fields. Runs from scripts and MCP save too.
//! - Filling ([`saved_values`], used by the dialog hook in `gears::dialog_hook`): while
//!   `start_from` is `last` and no gear is edited, the hook reads that key and replies each value
//!   that still fits the current schema as the field's `default`. The app never puts a `default`
//!   into a field the user has edited, nor into a key a script passed.
//!
//! `start_from` is `defaults` unless it is chosen: the hook can't tell a dialog from a script or
//! an MCP call (both get the same hook), so a call that leaves the key out never gets a remembered
//! value, and the same call always makes the same gear (doc/08, doc/12).

use crate::presets::{self, Recommended};
use serde_json::{Map, Value};

/// The field and its values, in dialog order (the first is the default).
pub const FIELD: &str = "start_from";
pub const DEFAULTS: &str = "defaults";
pub const LAST: &str = "last";
pub const CHOICES: [&str; 2] = [DEFAULTS, LAST];

/// What is not kept: the picks (they may not match another design), the editing fields and the
/// choice itself.
pub const NOT_SAVED: [&str; 5] = ["position", "axis", "gear", "keep_placement", FIELD];

/// The user-storage key of an entry's last values.
pub fn key(entry: &str) -> String {
    format!("last.{entry}")
}

/// Reads `start_from`: absent or null is `defaults`.
pub fn read(v: Option<&Value>) -> Result<&'static str, String> {
    match v {
        None | Some(Value::Null) => Ok(DEFAULTS),
        Some(Value::String(s)) => CHOICES.iter().copied().find(|c| c == s).ok_or_else(|| format!("must be one of {} (got `{s}`)", CHOICES.join(" / "))),
        Some(_) => Err("must be text".into()),
    }
}

/// What a successful run keeps: the values it was given, without [`NOT_SAVED`] and nulls. While a
/// recommended preset is active, the fields it governs are kept with the values the gear was
/// built with (not whatever was sent for them).
pub fn to_save(entry: &str, received: &Value, recommended: Option<&Recommended>) -> Value {
    let mut kept = received.as_object().cloned().unwrap_or_default();
    kept.retain(|key, value| !value.is_null() && !NOT_SAVED.contains(&key.as_str()));
    if let Some(rec) = recommended {
        for f in presets::governed(entry) {
            kept.insert((*f).into(), Value::from(rec.get(f).unwrap()));
        }
    }
    Value::Object(kept)
}

// -------------------------------------------------------------------------------------------------
// The schema, as plugin.json declares it

/// plugin.json, built into the component: the hook checks saved values against the schema the
/// dialog uses.
const MANIFEST: &str = include_str!("../../first-gear-maker/plugin.json");

/// An entry's properties with every `$ref` resolved (a key beside a `$ref` replaces the
/// definition's own), or `None` for an entry that has none.
pub fn properties(entry: &str) -> Option<Map<String, Value>> {
    let m: Value = serde_json::from_str(MANIFEST).ok()?;
    let e = m["runtime"]["entries"].as_array()?.iter().find(|e| e["name"] == entry)?;
    let mut out = Map::new();
    for (k, v) in e["input_schema"]["properties"].as_object()? {
        let mut field = match v.get("$ref").and_then(Value::as_str) {
            Some(r) => m["$defs"][r.trim_start_matches("#/$defs/")].clone(),
            None => v.clone(),
        };
        for (kk, vv) in v.as_object()? {
            if kk != "$ref" {
                field[kk] = vv.clone();
            }
        }
        out.insert(k.clone(), field);
    }
    Some(out)
}

/// Whether a value fits a property: its type, `minimum`/`maximum` and choices. Anything this
/// plugin's gear dialogs don't use (arrays, objects) never fits, so it is never suggested.
pub fn fits(property: &Value, value: &Value) -> bool {
    let within = |v: f64| {
        v.is_finite()
            && property.get("minimum").and_then(Value::as_f64).is_none_or(|lo| v >= lo)
            && property.get("maximum").and_then(Value::as_f64).is_none_or(|hi| v <= hi)
    };
    let fits_type = match property.get("type").and_then(Value::as_str) {
        Some("number") => value.as_f64().is_some_and(within),
        Some("integer") => (value.is_i64() || value.is_u64()) && value.as_f64().is_some_and(within),
        Some("boolean") => value.is_boolean(),
        Some("string") => value.is_string(),
        _ => false,
    };
    let in_one_of = property.get("oneOf").and_then(Value::as_array).is_none_or(|options| options.iter().any(|o| o.get("const") == Some(value)));
    let in_enum = property.get("enum").and_then(Value::as_array).is_none_or(|options| options.contains(value));
    fits_type && in_one_of && in_enum
}

/// The same value for the dialog: numbers compare by value (2 and 2.0 are the same).
pub fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// The saved values that can be offered as defaults: those of a property the entry still has,
/// not in [`NOT_SAVED`], that fit the current schema. Anything else is left out quietly (an older
/// version may have had other fields or limits). `saved` that is not an object gives nothing.
pub fn saved_values(entry: &str, saved: &Value) -> Map<String, Value> {
    let Some(saved) = saved.as_object().filter(|s| !s.is_empty()) else { return Map::new() };
    let Some(props) = properties(entry) else { return Map::new() };
    saved
        .iter()
        .filter(|(k, v)| !NOT_SAVED.contains(&k.as_str()) && props.get(*k).is_some_and(|p| fits(p, v)))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The values as the dialog will show them once the saved defaults apply: a saved value replaces
/// a received one that is absent or still the field's schema default (the app sends an untouched
/// field with its value from before the hook's defaults). A received value that differs from the
/// schema default was edited, or passed by a script: the app keeps it, and so does this view.
pub fn view(entry: &str, values: &Value, saved: &Map<String, Value>) -> Value {
    let mut view = values.as_object().cloned().unwrap_or_default();
    if saved.is_empty() {
        return Value::Object(view);
    }
    let props = properties(entry).unwrap_or_default();
    for (k, v) in saved {
        let untouched = match view.get(k) {
            None | Some(Value::Null) => true,
            Some(got) => props.get(k).and_then(|p| p.get("default")).is_some_and(|d| same(got, d)),
        };
        if untouched {
            view.insert(k.clone(), v.clone());
        }
    }
    Value::Object(view)
}
