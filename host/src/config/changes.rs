//! What a save is about to change, as readable lines for the log, so a setting that drifts with
//! nobody touching it can be traced.

use std::collections::BTreeMap;

/// The settings whose value differs between `old` and `new`, both config.toml text, each named
/// with its section (`tablets.<serial>.fps`): the same key appears once globally and once per
/// device, so comparing bare keys reports changes that never happened (record 112).
pub fn describe(old: &str, new: &str) -> Vec<String> {
    let (Some(before), Some(after)) = (settings(old), settings(new)) else {
        return Vec::new();
    };
    let changed = after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(*v))
        .map(|(k, v)| {
            let was = before.get(k).map_or("<unset>".into(), |v| v.to_string());
            format!("{k} = {v} (was {was})")
        });
    let removed = before
        .iter()
        .filter(|(k, _)| !after.contains_key(*k))
        .map(|(k, v)| format!("{k} removed (was {v})"));
    changed.chain(removed).collect()
}

/// Every setting of a config.toml text by its full dotted path; `None` if it is not TOML.
fn settings(text: &str) -> Option<BTreeMap<String, toml::Value>> {
    let mut out = BTreeMap::new();
    flatten("", &toml::from_str::<toml::Table>(text).ok()?, &mut out);
    Some(out)
}

/// Add the values of `table`, found at `prefix`, to `out`.
fn flatten(prefix: &str, table: &toml::Table, out: &mut BTreeMap<String, toml::Value>) {
    for (key, value) in table {
        // Keys such as `10.0.0.2:5555` are quoted so the dots are not read as sections.
        let bare = key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let key = if bare {
            key.clone()
        } else {
            format!("\"{key}\"")
        };
        let path = if prefix.is_empty() {
            key
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            toml::Value::Table(inner) => flatten(&path, inner, out),
            other => {
                out.insert(path, other.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    /// Record 112: the same key in two sections must not be compared across them. Saving a file
    /// unchanged reported "fps = 60 (was 90)" and `wifi_address = ""` (was an address).
    #[test]
    fn an_unchanged_file_with_device_sections_reports_nothing() {
        let text = "fps = 60\nwifi_address = \"\"\n\n[tablets.A]\nfps = 90\nwifi_address = \"10.0.0.2:5555\"\n\n[tablets.B]\nfps = 30\n";
        assert_eq!(describe(text, text), Vec::<String>::new());
    }

    /// A real change names the section it is in.
    #[test]
    fn a_change_is_reported_with_its_section() {
        let old = "fps = 60\n\n[tablets.\"10.0.0.2:5555\"]\nfps = 90\n";
        let new = "fps = 60\n\n[tablets.\"10.0.0.2:5555\"]\nfps = 30\n";
        assert_eq!(
            describe(old, new),
            vec!["tablets.\"10.0.0.2:5555\".fps = 30 (was 90)".to_string()]
        );
    }

    /// Added and removed keys are both reported; the order of the sections does not matter.
    #[test]
    fn added_and_removed_keys_are_reported_and_order_is_ignored() {
        let old = "a = 1\nb = 2\n\n[tablets.A]\nx = 1\n\n[tablets.B]\nx = 2\n";
        let new = "a = 1\nc = 3\n\n[tablets.B]\nx = 2\n\n[tablets.A]\nx = 1\n";
        assert_eq!(
            describe(old, new),
            vec![
                "c = 3 (was <unset>)".to_string(),
                "b removed (was 2)".to_string()
            ]
        );
    }
}
