//! Latte's entry in Hermes' `config.yaml`, changed as text so its comments stay. Every
//! change is read back, and refused unless it changed Latte's entry and nothing else, so a
//! layout this doesn't know is left as it is.

use serde_yaml_ng::{Mapping, Value};

use super::ENTRY;

const SERVERS: &str = "mcp_servers";

fn parse(text: &str) -> Result<Mapping, String> {
    match serde_yaml_ng::from_str(text) {
        Ok(Value::Mapping(map)) => Ok(map),
        Ok(Value::Null) => Ok(Mapping::new()),
        Ok(_) => Err("isn't a list of settings".to_owned()),
        Err(e) => Err(format!("isn't valid YAML ({e})")),
    }
}

/// The program Latte's entry runs.
pub fn command(text: &str) -> Option<String> {
    let command = parse(text)
        .ok()?
        .get(SERVERS)?
        .get(ENTRY)?
        .get("command")?
        .as_str()?
        .to_owned();
    Some(command)
}

/// Adds Latte's entry, or changes the command of the one there.
pub fn add(text: &str, command: &str) -> Result<String, String> {
    let before = parse(text)?;
    let mut expected = before.clone();
    let servers = expected.entry(SERVERS.into()).or_insert(Value::Null);
    if servers.is_null() {
        *servers = Value::Mapping(Mapping::new());
    }
    let servers = servers
        .as_mapping_mut()
        .ok_or_else(|| format!("has an {SERVERS} that isn't a group"))?;
    if let Some(Value::Mapping(entry)) = servers.get_mut(ENTRY) {
        entry.insert("command".into(), command.into());
    } else {
        let mut entry = Mapping::new();
        entry.insert("command".into(), command.into());
        entry.insert("args".into(), Value::Sequence(Vec::new()));
        servers.insert(ENTRY.into(), Value::Mapping(entry));
    }

    let mut doc = Lines::new(text);
    // A JSON string is a YAML one too.
    let command = Value::from(command);
    let command = serde_json::to_string(&command).map_err(|e| e.to_string())?;
    if let Some(entry) = doc.entry() {
        let at = (entry.start + 1..entry.end)
            .find(|&i| key(&doc.lines[i]) == Some("command"))
            .ok_or_else(unknown_layout)?;
        let indent = " ".repeat(indent(&doc.lines[at]));
        doc.lines[at] = format!("{indent}command: {command}{}", doc.newline);
    } else {
        let at = match doc.servers() {
            Some(at) => {
                // `mcp_servers: {}` and `mcp_servers: null` have to open up for the entry.
                if before.get(SERVERS).is_none_or(is_empty) {
                    doc.lines[at] = format!("{SERVERS}:{}", doc.newline);
                }
                at + 1
            }
            None => {
                if let Some(last) = doc.lines.last_mut()
                    && !last.ends_with('\n')
                {
                    last.push_str(doc.newline);
                }
                doc.lines.push(format!("{SERVERS}:{}", doc.newline));
                doc.lines.len()
            }
        };
        let pad = " ".repeat(doc.child_indent(at - 1).unwrap_or(2));
        let newline = doc.newline;
        doc.lines.splice(
            at..at,
            [
                format!("{pad}{ENTRY}:{newline}"),
                format!("{pad}  command: {command}{newline}"),
                format!("{pad}  args: []{newline}"),
            ],
        );
    }
    checked(doc, &expected)
}

/// Takes Latte's entry out, and `mcp_servers` with it if nothing else is there.
pub fn remove(text: &str) -> Result<String, String> {
    let mut expected = parse(text)?;
    if let Some(servers) = expected.get_mut(SERVERS).and_then(Value::as_mapping_mut) {
        servers.shift_remove(ENTRY);
    }
    let mut doc = Lines::new(text);
    let entry = doc.entry().ok_or_else(unknown_layout)?;
    doc.lines.drain(entry);
    if expected.get(SERVERS).is_none_or(is_empty)
        && let Some(at) = doc.servers()
    {
        doc.lines.remove(at);
    }
    checked(doc, &expected)
}

fn unknown_layout() -> String {
    format!("has its {SERVERS} set out in a way Latte Books can't change")
}

fn is_empty(value: &Value) -> bool {
    value.is_null() || value.as_mapping().is_some_and(Mapping::is_empty)
}

/// The changed text, if it says what was meant.
fn checked(doc: Lines, expected: &Mapping) -> Result<String, String> {
    let text = doc.lines.concat();
    let without_empty = |mut map: Mapping| {
        if map.get(SERVERS).is_some_and(is_empty) {
            map.shift_remove(SERVERS);
        }
        map
    };
    match parse(&text) {
        Ok(after) if without_empty(after.clone()) == without_empty(expected.clone()) => Ok(text),
        _ => Err(unknown_layout()),
    }
}

struct Lines {
    lines: Vec<String>,
    newline: &'static str,
}

impl Lines {
    fn new(text: &str) -> Self {
        Self {
            lines: text.split_inclusive('\n').map(str::to_owned).collect(),
            newline: if text.contains("\r\n") { "\r\n" } else { "\n" },
        }
    }

    /// The line of the top-level `mcp_servers`.
    fn servers(&self) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| indent(line) == 0 && key(line) == Some(SERVERS))
    }

    /// How far in the lines under `at` start, if it has any.
    fn child_indent(&self, at: usize) -> Option<usize> {
        self.lines[at + 1..]
            .iter()
            .find(|line| !is_blank(line))
            .map(|line| indent(line))
            .filter(|&n| n > indent(&self.lines[at]))
    }

    /// The lines of Latte's entry.
    fn entry(&self) -> Option<std::ops::Range<usize>> {
        let servers = self.servers()?;
        let level = self.child_indent(servers)?;
        let mut start = None;
        let mut end = servers;
        for (i, line) in self.lines.iter().enumerate().skip(servers + 1) {
            if is_blank(line) {
                continue;
            }
            let here = indent(line);
            if here < level || (here == level && start.is_some()) {
                break;
            }
            if here == level && key(line) == Some(ENTRY) {
                start = Some(i);
            }
            end = i + 1;
        }
        Some(start?..end)
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#')
}

/// The key a line starts with.
fn key(line: &str) -> Option<&str> {
    let (key, rest) = line.trim().split_once(':')?;
    (rest.is_empty() || rest.starts_with([' ', '\t']))
        .then(|| key.trim_end().trim_matches(['"', '\'']))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER: &str = r"C:\Latte Books\latte-mcp.exe";

    /// Connecting and disconnecting gives back the same text.
    #[test]
    fn everything_else_stays() {
        for before in [
            "",
            "# mine\nmodel:\n  default: qwen3 # local\n",
            "mcp_servers:\n  # files\n  files:\n    command: npx\n    args: [\"-y\", \"fs\"]\n\n# after\nagent:\n  max_turns: 90\n",
            "mcp_servers:\n    files:\n        command: npx\nagent: {}\n",
            "model: a\r\nmcp_servers:\r\n  files:\r\n    command: npx\r\n",
        ] {
            let after = add(before, SERVER).unwrap();
            assert_eq!(command(&after).as_deref(), Some(SERVER), "{after}");
            assert_eq!(remove(&after).unwrap(), before);
        }
    }

    #[test]
    fn an_empty_group_and_a_missing_last_newline_take_the_entry() {
        for before in [
            "mcp_servers: {}\nmodel: a\n",
            "mcp_servers:\nmodel: a\n",
            "mcp_servers: null # none yet\nmodel: a\n",
            "model: a",
        ] {
            let after = add(before, SERVER).unwrap();
            assert_eq!(command(&after).as_deref(), Some(SERVER));
            assert_eq!(remove(&after).unwrap(), "model: a\n");
        }
    }

    #[test]
    fn what_was_set_on_the_entry_stays_when_it_moves() {
        let before = "mcp_servers:\n  latte-books:\n    command: old\n    args: []\n    enabled: false\n  files:\n    command: npx\n";
        let after = add(before, "new").unwrap();
        assert_eq!(after, before.replace("command: old", "command: \"new\""));
        assert_eq!(
            remove(&after).unwrap(),
            "mcp_servers:\n  files:\n    command: npx\n"
        );
    }

    #[test]
    fn a_layout_it_cant_change_is_refused() {
        for bad in [
            "mcp_servers: {files: {command: npx}}\n",
            "mcp_servers: [a]\n",
            "{model: a}\n",
            "a: [\n",
            "- a\n",
        ] {
            assert!(add(bad, SERVER).is_err(), "{bad}");
        }
    }
}
