//! First Gear Maker: a SolidCraft command plugin that generates involute gears.
//!
//! - `involute`: tooth profile maths.
//! - `sketch`: a finished sketch in SolidCraft's design format, for `timeline.add`.
//! - `placement`: where the gear goes, from picks in the viewport.
//! - `gears`: the entries.
//! - `edit`: editing a gear in place: its record in the design, the update and `edit-gear`.
//! - `plan`: a gear as a list of steps, and making a new gear from it.
//! - `presets`: the "Recommended values" dropdown and the dialog hook's reply.
//! - `last`: "Start from: Last used": the values a gear entry keeps in the user's settings.
//! - `center`: the center distance calculator (a read entry) and its result rows.
//!
//! Only this file knows about WebAssembly; the rest builds and tests natively.

pub mod center;
pub mod edit;
pub mod gears;
pub mod involute;
pub mod last;
pub mod placement;
pub mod plan;
pub mod presets;
pub mod sketch;

#[cfg(target_arch = "wasm32")]
mod guest {
    // `command-dialog-plugin` is `command-plugin` plus the dialog hook (`dialog-provider`).
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use crate::gears::{self, Fail};
    use craft::plugin::types::{FieldFailure, PluginError};
    use craft::plugin::{commands, control, forms, log, user_storage};
    use serde_json::Value;

    struct WasmHost {
        /// The error of the host call that failed, handed back to SolidCraft as it came.
        error: Option<PluginError>,
    }

    impl gears::Host for WasmHost {
        fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
            if control::cancelled() {
                self.error = Some(PluginError::Cancelled);
                return Err(Fail::Host);
            }
            match commands::run(command, &args.to_string()) {
                Ok(reply) => Ok(serde_json::from_str(&reply).unwrap_or(Value::Null)),
                Err(e) => {
                    self.error = Some(e);
                    Err(Fail::Host)
                }
            }
        }
        fn progress(&mut self, fraction: f32, message: &str) {
            control::progress(fraction, message);
        }
        fn log(&mut self, message: &str) {
            log::log(log::Level::Info, message);
        }
        fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Fail> {
            forms::open(entry, &params.to_string()).map_err(|e| {
                self.error = Some(e);
                Fail::Host
            })
        }
        fn user_get(&mut self, key: &str) -> Option<String> {
            user_storage::get(key).ok().flatten()
        }
        fn user_set(&mut self, key: &str, value: &str) -> Result<(), String> {
            user_storage::set(key, value).map_err(|e| describe(&e))
        }
    }

    /// A host error in words, for a log line.
    fn describe(e: &PluginError) -> String {
        match e {
            PluginError::PermissionDenied(s) | PluginError::LimitExceeded(s) | PluginError::Trap(s) | PluginError::Unsupported(s) => s.clone(),
            PluginError::CommandFailed(f) => format!("{}: {}", f.command, f.reason),
            PluginError::InvalidManifest(f) | PluginError::InvalidInput(f) => format!("{}: {}", f.field, f.reason),
            PluginError::Cancelled => "cancelled".into(),
        }
    }

    struct Plugin;

    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value = if params.trim().is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&params).map_err(|e| PluginError::InvalidInput(FieldFailure { field: "params".into(), reason: e.to_string() }))?
            };
            let mut host = WasmHost { error: None };
            match gears::execute(&mut host, &entry, &params) {
                Ok(summary) => Ok(summary.to_string()),
                Err(Fail::Invalid { field, reason }) => Err(PluginError::InvalidInput(FieldFailure { field, reason })),
                Err(Fail::Unsupported(reason)) => Err(PluginError::Unsupported(reason)),
                Err(Fail::Host) => Err(host.error.take().unwrap_or_else(|| PluginError::Trap("host call failed".into()))),
            }
        }
    }

    impl exports::craft::plugin::dialog_provider::Guest for Plugin {
        /// The dialog hook: the patch for the current values. Its host calls only read: the values
        /// used last, with "Start from: Last used" (user storage is read only in a hook), and in the
        /// calculator, the record of a picked gear (`storage.get`, `document.inspect`).
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let values: Value = serde_json::from_str(&values).unwrap_or(Value::Null);
            let mut host = WasmHost { error: None };
            Ok(gears::dialog_hook(&mut host, &entry, &values).to_string())
        }
    }

    export!(Plugin);
}
