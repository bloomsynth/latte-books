//! Latte's entry in a JSON config, changed without touching the comments and layout around
//! it: Zed's and OpenCode's are written by hand, with comments.

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use serde_json::Value;

use super::ENTRY;

/// Where a config keeps its servers: the keys down to the object that holds them.
pub type Place = &'static [&'static str];

fn parse(text: &str) -> Result<CstRootNode, String> {
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    // Some Windows editors start a file with a byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    CstRootNode::parse(text, &options).map_err(|e| format!("isn't valid JSON ({e})"))
}

fn servers(root: &CstRootNode, place: Place) -> Option<CstObject> {
    place
        .iter()
        .try_fold(root.object_value()?, |object, key| object.object_value(key))
}

/// The program Latte's entry runs: `command`, or its first part where that is a list.
pub fn command(text: &str, places: &[Place]) -> Option<String> {
    let root = parse(text).ok()?;
    let entry = places
        .iter()
        .find_map(|place| servers(&root, place)?.get(ENTRY))?
        .object_value()?
        .to_serde_value()?;
    let command = entry.get("command")?;
    command
        .as_str()
        .or_else(|| command.get(0)?.as_str())
        .map(str::to_owned)
}

/// Adds `entry` in the deepest of `places` the config already has, so it goes beside the other
/// servers, or else in the first. Or sets its fields in the entry already there,
/// which keeps anything else the person set on it.
pub fn add(text: &str, places: &[Place], entry: &Value) -> Result<String, String> {
    let root = parse(text)?;
    let fields = entry.as_object().expect("an entry is an object");
    let existing = places
        .iter()
        .find_map(|place| servers(&root, place)?.get(ENTRY));
    if let Some(object) = existing.as_ref().and_then(|e| e.object_value()) {
        for (key, value) in fields {
            match object.get(key) {
                Some(field) => field.set_value(input(value)),
                None => {
                    object.append(key, input(value));
                }
            }
        }
    } else if let Some(existing) = existing {
        existing.set_value(input(entry));
    } else {
        let place = places
            .iter()
            .filter(|place| servers(&root, place).is_some())
            .max_by_key(|place| place.len())
            .unwrap_or(&places[0]);
        let mut object = root.object_value_or_create().ok_or("isn't a JSON object")?;
        for key in *place {
            object = object
                .object_value_or_create(key)
                .ok_or_else(|| format!("has a \"{key}\" that isn't an object"))?;
        }
        object.append(ENTRY, input(entry));
    }
    Ok(root.to_string())
}

/// Takes Latte's entry out of every one of `places`.
pub fn remove(text: &str, places: &[Place]) -> Result<String, String> {
    let root = parse(text)?;
    for place in places {
        if let Some(entry) = servers(&root, place).and_then(|s| s.get(ENTRY)) {
            entry.remove();
        }
    }
    Ok(root.to_string())
}

fn input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(b) => CstInputValue::Bool(*b),
        Value::Number(n) => CstInputValue::Number(n.to_string()),
        Value::String(s) => CstInputValue::String(s.clone()),
        Value::Array(list) => CstInputValue::Array(list.iter().map(input).collect()),
        Value::Object(map) => {
            CstInputValue::Object(map.iter().map(|(k, v)| (k.clone(), input(v))).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ZED: &[Place] = &[&["context_servers"]];
    const OPENCODE: &[Place] = &[&["mcp"], &["mcp", "servers"]];

    #[test]
    fn comments_and_trailing_commas_stay() {
        let before =
            "// Zed settings\n{\n  \"theme\": \"One Dark\", // mine\n  \"vim_mode\": true,\n}\n";
        let entry = json!({ "command": "C:\\Latte Books\\latte-mcp.exe", "args": [] });
        let after = add(before, ZED, &entry).unwrap();
        assert!(after.starts_with("// Zed settings\n{\n  \"theme\": \"One Dark\", // mine\n"));
        assert_eq!(
            command(&after, ZED).as_deref(),
            Some("C:\\Latte Books\\latte-mcp.exe")
        );
        let removed = remove(&after, ZED).unwrap();
        assert!(removed.contains("// mine"));
        assert_eq!(command(&removed, ZED), None);
    }

    #[test]
    fn what_was_set_on_the_entry_stays_when_it_moves() {
        let before =
            r#"{"context_servers":{"latte-books":{"command":"old","args":[],"enabled":false}}}"#;
        let after = add(before, ZED, &json!({ "command": "new", "args": [] })).unwrap();
        let value = parse(&after).unwrap().to_serde_value().unwrap();
        assert_eq!(
            value["context_servers"][ENTRY],
            json!({ "command": "new", "args": [], "enabled": false })
        );
    }

    /// OpenCode 2 keeps servers in `mcp.servers` and still reads 1's `mcp`, so a config
    /// moved to the new shape keeps its one entry there.
    #[test]
    fn an_entry_in_opencodes_newer_place_is_used() {
        let before = r#"{"mcp":{"servers":{"latte-books":{"type":"local","command":["old"]}}}}"#;
        assert_eq!(command(before, OPENCODE).as_deref(), Some("old"));
        let entry = json!({ "type": "local", "command": ["new"] });
        let after = add(before, OPENCODE, &entry).unwrap();
        let value = parse(&after).unwrap().to_serde_value().unwrap();
        assert_eq!(value, json!({ "mcp": { "servers": { ENTRY: entry } } }));
        assert_eq!(command(&remove(&after, OPENCODE).unwrap(), OPENCODE), None);
    }

    #[test]
    fn the_entry_goes_beside_the_servers_already_there() {
        let entry = json!({ "type": "local", "command": ["new"] });
        for (before, servers) in [
            (r#"{"mcp":{"servers":{"files":{}}}}"#, "/mcp/servers"),
            (r#"{"mcp":{"files":{}}}"#, "/mcp"),
        ] {
            let after = add(before, OPENCODE, &entry).unwrap();
            let value = parse(&after).unwrap().to_serde_value().unwrap();
            let expected = json!({ "files": {}, ENTRY: entry });
            assert_eq!(value.pointer(servers), Some(&expected), "{after}");
        }
    }

    #[test]
    fn a_config_that_cant_take_an_entry_is_refused() {
        let entry = json!({ "command": "x" });
        for bad in ["{", "[]", r#"{"context_servers":[]}"#, "{'a': 1}"] {
            assert!(add(bad, ZED, &entry).is_err(), "{bad}");
        }
    }
}
