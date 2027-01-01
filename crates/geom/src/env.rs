//! TANIT's environment variables, read in one place.
//!
//! Every variable is `TANIT_<NAME>` (with `TANIT_<NAME>` fallback).

use std::ffi::OsString;

/// The prefix.
pub const PREFIX: &str = "TANIT_";

/// `TANIT_<name>` (or `TANIT_<name>`). `name` is the part after the prefix, e.g. `"RECOVERY_DIR"`.
pub fn var_os(name: &str) -> Option<OsString> {
    lookup(name, |k| std::env::var_os(k))
}

/// [`var_os`] as UTF-8; a value that is not valid UTF-8 counts as unset.
pub fn var(name: &str) -> Option<String> {
    var_os(name).and_then(|v| v.into_string().ok())
}

fn lookup(name: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    get(&format!("TANIT_{name}")).or_else(|| get(&format!("TANIT_{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let m: HashMap<String, OsString> = pairs.iter().map(|(k, v)| ((*k).to_string(), OsString::from(*v))).collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn the_prefixed_variable_is_read() {
        let get = env(&[("TANIT_RECOVERY_DIR", "/new")]);
        assert_eq!(lookup("RECOVERY_DIR", get), Some(OsString::from("/new")));
    }

    #[test]
    fn the_fallback_variable_is_read() {
        let get = env(&[("TANIT_RECOVERY_DIR", "/old")]);
        assert_eq!(lookup("RECOVERY_DIR", get), Some(OsString::from("/old")));
    }

    #[test]
    fn unset_is_none() {
        assert_eq!(lookup("WAYLAND", env(&[("OTHER", "1")])), None);
    }
}
