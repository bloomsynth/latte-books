//! Connecting AI assistants to Latte Books, as DaVinci Resolve 21.1's "Setup AI
//! Assistants" does: an entry for `latte-mcp` goes into each assistant's own config, and
//! disconnecting takes out only that entry.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

mod jsonc;
mod yaml;

/// The name of Latte's entry in an assistant's config.
pub const ENTRY: &str = "latte-books";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    ClaudeDesktop,
    ClaudeCode,
    /// OpenAI's: the ChatGPT desktop app and Codex share one config, Codex's
    /// `config.toml`, so one entry connects both.
    Codex,
    Cursor,
    /// Copilot in VS Code, which shares its config with Copilot's command line.
    VsCode,
    Zed,
    Antigravity,
    /// Nous Research's Hermes Agent.
    Hermes,
    OpenCode,
    Pi,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Claude Desktop",
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "ChatGPT Codex",
            Self::Cursor => "Cursor",
            Self::VsCode => "VS Code (GitHub Copilot)",
            Self::Zed => "Zed",
            Self::Antigravity => "Google Antigravity",
            Self::Hermes => "Hermes Agent",
            Self::OpenCode => "OpenCode",
            Self::Pi => "Pi",
        }
    }

    /// What to do after connecting for the assistant to see Latte.
    pub fn after_connecting(self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Quit and reopen Claude Desktop.",
            Self::Cursor => "Reopen Cursor.",
            Self::Codex => "Restart ChatGPT and use a Codex or Work chat.",
            Self::VsCode => "Reopen VS Code.",
            Self::Zed => "Reopen Zed.",
            Self::Antigravity => "Reopen Antigravity.",
            Self::OpenCode => "Reopen OpenCode.",
            Self::ClaudeCode | Self::Hermes | Self::Pi => "Start a new session.",
        }
    }

    /// Whether the assistant, as it comes, asks the person before it uses a tool that
    /// changes something. Those that don't have only what `latte-mcp` tells them: to save
    /// drafts, and to ask before submitting.
    pub fn asks_first(self) -> bool {
        !matches!(self, Self::Hermes | Self::OpenCode | Self::Pi)
    }

    /// Where the assistant's JSON config keeps its servers, the place to add one first.
    fn places(self) -> &'static [jsonc::Place] {
        match self {
            Self::Zed => &[&["context_servers"]],
            // OpenCode 2 moved them to `mcp.servers`, and reads both.
            Self::OpenCode => &[&["mcp"], &["mcp", "servers"]],
            _ => &[&["mcpServers"]],
        }
    }

    /// Latte's entry in the assistant's JSON config.
    fn entry(self, command: &str) -> Value {
        match self {
            Self::ClaudeCode => {
                json!({ "type": "stdio", "command": command, "args": [], "env": {} })
            }
            Self::VsCode => {
                json!({ "type": "stdio", "command": command, "args": [], "tools": ["*"] })
            }
            Self::OpenCode => json!({ "type": "local", "command": [command] }),
            _ => json!({ "command": command, "args": [] }),
        }
    }
}

/// An assistant this computer may have, and where its config is.
#[derive(Debug, Clone, PartialEq)]
pub struct Assistant {
    pub kind: Kind,
    pub config: PathBuf,
    /// Whether the assistant looks to be on this computer.
    pub found: bool,
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// A folder named by an environment variable, if it is set.
fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

/// The assistants Latte can connect, found or not, in the order the page shows them:
/// Claude, OpenAI and Google, then the rest by how popular they are.
pub fn all() -> Vec<Assistant> {
    let Some(home) = home() else {
        return Vec::new();
    };
    let desktop_dir = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Claude"))
    } else if cfg!(target_os = "macos") {
        Some(
            home.join("Library")
                .join("Application Support")
                .join("Claude"),
        )
    } else {
        Some(home.join(".config").join("Claude"))
    };
    let codex_dir = env_dir("CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
    let mut list = Vec::new();
    if let Some(dir) = desktop_dir {
        list.push(Assistant {
            kind: Kind::ClaudeDesktop,
            found: dir.is_dir(),
            config: dir.join("claude_desktop_config.json"),
        });
    }
    let claude_json = home.join(".claude.json");
    list.push(Assistant {
        kind: Kind::ClaudeCode,
        found: claude_json.is_file() || home.join(".claude").is_dir(),
        config: claude_json,
    });
    list.push(Assistant {
        kind: Kind::Codex,
        found: codex_dir.is_dir() || chatgpt_installed(&home),
        config: codex_dir.join("config.toml"),
    });
    let gemini_dir = home.join(".gemini");
    list.push(Assistant {
        kind: Kind::Antigravity,
        // `.gemini` alone may be Gemini CLI's.
        found: ["antigravity", "antigravity-cli", "config"]
            .iter()
            .any(|name| gemini_dir.join(name).is_dir()),
        config: gemini_dir.join("config").join("mcp_config.json"),
    });
    let cursor_dir = home.join(".cursor");
    list.push(Assistant {
        kind: Kind::Cursor,
        found: cursor_dir.is_dir(),
        config: cursor_dir.join("mcp.json"),
    });
    // VS Code's Copilot reads Copilot's own config, not VS Code's `mcp.json`, which is for
    // the older chat that goes away in February 2027.
    let copilot_dir = env_dir("COPILOT_HOME").unwrap_or_else(|| home.join(".copilot"));
    list.push(Assistant {
        kind: Kind::VsCode,
        found: copilot_dir.is_dir() || home.join(".vscode").is_dir(),
        config: copilot_dir.join("mcp-config.json"),
    });
    let xdg_dir = env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    if let Some(dir) = hermes_dir(&home) {
        list.push(Assistant {
            kind: Kind::Hermes,
            found: dir.is_dir(),
            config: dir.join("config.yaml"),
        });
    }
    // OpenCode uses `.config` on every system.
    let opencode_dir = xdg_dir.join("opencode");
    list.push(Assistant {
        kind: Kind::OpenCode,
        found: opencode_dir.is_dir(),
        config: opencode_config(&opencode_dir),
    });
    let pi_dir = env_dir("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi").join("agent"));
    list.push(Assistant {
        kind: Kind::Pi,
        found: pi_dir.is_dir(),
        config: pi_dir.join("mcp.json"),
    });
    let zed_dir = if cfg!(windows) {
        env_dir("APPDATA").map(|dir| dir.join("Zed"))
    } else if cfg!(target_os = "macos") {
        Some(home.join(".config").join("zed"))
    } else {
        Some(xdg_dir.join("zed"))
    };
    if let Some(dir) = zed_dir {
        list.push(Assistant {
            kind: Kind::Zed,
            found: dir.is_dir(),
            config: dir.join("settings.json"),
        });
    }
    list
}

/// Hermes' folder (`get_hermes_home` in its `hermes_constants.py`), or that of the profile
/// made the default with `hermes profile use`.
fn hermes_dir(home: &Path) -> Option<PathBuf> {
    if let Some(dir) = env_dir("HERMES_HOME") {
        return Some(dir);
    }
    let root = if cfg!(windows) {
        env_dir("LOCALAPPDATA")?.join("hermes")
    } else {
        home.join(".hermes")
    };
    let profile = std::fs::read_to_string(root.join("active_profile")).unwrap_or_default();
    let profile = profile.trim();
    if !profile.is_empty() && profile != "default" {
        let dir = root.join("profiles").join(profile);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    Some(root)
}

/// OpenCode's config in `dir`. It reads `opencode.json` and `opencode.jsonc` together: the
/// one with Latte's entry, or else the one that is there.
fn opencode_config(dir: &Path) -> PathBuf {
    let files = [dir.join("opencode.jsonc"), dir.join("opencode.json")];
    let connected = files.iter().find(|file| {
        read(file)
            .ok()
            .flatten()
            .is_some_and(|text| jsonc::command(&text, Kind::OpenCode.places()).is_some())
    });
    connected
        .or_else(|| files.iter().find(|file| file.is_file()))
        .unwrap_or(&files[1])
        .clone()
}

/// What to paste into an assistant that isn't in the list: the entry most of them read.
pub fn setup_text(server: &Path) -> String {
    let entry = json!({ "command": server.to_string_lossy(), "args": [] });
    let text = json!({ "mcpServers": { ENTRY: entry } });
    serde_json::to_string_pretty(&text).expect("JSON text")
}

/// Whether the ChatGPT desktop app is installed: from the Microsoft Store on Windows, where
/// it is the OpenAI.Codex package, or in Applications on a Mac.
fn chatgpt_installed(home: &Path) -> bool {
    if cfg!(windows) {
        let Some(packages) =
            std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Packages"))
        else {
            return false;
        };
        std::fs::read_dir(packages).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with("OpenAI."))
        })
    } else if cfg!(target_os = "macos") {
        Path::new("/Applications/ChatGPT.app").is_dir()
            || home.join("Applications").join("ChatGPT.app").is_dir()
    } else {
        false
    }
}

/// `latte-mcp` beside the running app, if it is there.
pub fn server_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "latte-mcp.exe"
    } else {
        "latte-mcp"
    };
    let path = exe.with_file_name(name);
    path.is_file().then_some(path)
}

fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Couldn't read {}: {e}", path.display())),
    }
}

/// Writes through a file beside it, so the assistant never reads half a config. A config
/// that is a link to a file kept elsewhere stays one, and who may read it stays the same:
/// some hold keys.
fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let path = &std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut temp = path.as_os_str().to_owned();
    temp.push(".latte-tmp");
    let temp = PathBuf::from(temp);
    let written = std::fs::File::create(&temp).and_then(|mut file| {
        if let Ok(old) = std::fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        drop(file);
        std::fs::rename(&temp, path)
    });
    written.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("Couldn't write {}: {e}", path.display())
    })
}

fn read_toml(path: &Path) -> Result<toml_edit::DocumentMut, String> {
    read(path)?.unwrap_or_default().parse().map_err(|e| {
        format!(
            "{} isn't valid TOML ({e}), so it was left as it is",
            path.display()
        )
    })
}

impl Assistant {
    /// The `latte-mcp` the assistant's entry runs, if it has one.
    pub fn connected_to(&self) -> Option<PathBuf> {
        match self.kind {
            Kind::Codex => {
                let doc = read_toml(&self.config).ok()?;
                let command = doc
                    .get("mcp_servers")?
                    .get(ENTRY)?
                    .get("command")?
                    .as_str()?;
                Some(PathBuf::from(command))
            }
            Kind::Hermes => yaml::command(&read(&self.config).ok()??).map(PathBuf::from),
            kind => jsonc::command(&read(&self.config).ok()??, kind.places()).map(PathBuf::from),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected_to().is_some()
    }

    /// Adds Latte's entry, running `server`, or points it at `server`.
    pub fn connect(&self, server: &Path) -> Result<(), String> {
        let command = server.to_string_lossy().to_string();
        match self.kind {
            Kind::Codex => {
                let mut doc = read_toml(&self.config)?;
                let servers = doc
                    .entry("mcp_servers")
                    .or_insert_with(|| {
                        let mut table = toml_edit::Table::new();
                        table.set_implicit(true);
                        toml_edit::Item::Table(table)
                    })
                    .as_table_mut()
                    .ok_or("mcp_servers in the Codex config isn't a table")?;
                let mut entry = toml_edit::Table::new();
                entry.insert("command", toml_edit::value(command));
                entry.insert("args", toml_edit::value(toml_edit::Array::new()));
                servers.insert(ENTRY, toml_edit::Item::Table(entry));
                write(&self.config, &doc.to_string())
            }
            Kind::Hermes => self.change(|text| yaml::add(text, &command)),
            kind => self.change(|text| jsonc::add(text, kind.places(), &kind.entry(&command))),
        }
    }

    /// Changes the config's text, leaving the file as it is if that can't be done.
    fn change(&self, change: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
        let text = read(&self.config)?.unwrap_or_default();
        let text = change(&text)
            .map_err(|e| format!("{} {e}, so it was left as it is", self.config.display()))?;
        write(&self.config, &text)
    }

    /// Takes out Latte's entry, leaving the rest of the config.
    pub fn disconnect(&self) -> Result<(), String> {
        if !self.is_connected() {
            return Ok(());
        }
        match self.kind {
            Kind::Codex => {
                let mut doc = read_toml(&self.config)?;
                if let Some(servers) = doc
                    .get_mut("mcp_servers")
                    .and_then(|s| s.as_table_like_mut())
                {
                    servers.remove(ENTRY);
                }
                write(&self.config, &doc.to_string())
            }
            Kind::Hermes => self.change(yaml::remove),
            kind => self.change(|text| jsonc::remove(text, kind.places())),
        }
    }
}

/// Points every connected assistant at `server`, after the app was updated or moved.
pub fn update_entries(server: &Path) {
    for assistant in all() {
        if let Some(current) = assistant.connected_to()
            && current != server
        {
            let _ = assistant.connect(server);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("latte-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_json_config_keeps_everything_but_latte() {
        let dir = temp_dir("json");
        let config = dir.join("claude_desktop_config.json");
        std::fs::write(
            &config,
            r#"{"theme":"dark","mcpServers":{"other":{"command":"other.exe"}}}"#,
        )
        .unwrap();
        let assistant = Assistant {
            kind: Kind::ClaudeDesktop,
            config: config.clone(),
            found: true,
        };
        let server = dir.join("latte-mcp.exe");
        assistant.connect(&server).unwrap();
        assert_eq!(assistant.connected_to(), Some(server));
        let value: Value =
            serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(value["theme"], "dark");
        assert_eq!(value["mcpServers"]["other"]["command"], "other.exe");

        assistant.disconnect().unwrap();
        assert!(!assistant.is_connected());
        let value: Value =
            serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(value["mcpServers"]["other"]["command"], "other.exe");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_codex_config_keeps_its_comments() {
        let dir = temp_dir("toml");
        let config = dir.join("config.toml");
        let before =
            "# my settings\nmodel = \"gpt-5\"\n\n[mcp_servers.other]\ncommand = \"other\"\n";
        std::fs::write(&config, before).unwrap();
        let assistant = Assistant {
            kind: Kind::Codex,
            config: config.clone(),
            found: true,
        };
        let server = dir.join("latte-mcp");
        assistant.connect(&server).unwrap();
        assert_eq!(assistant.connected_to(), Some(server));
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.starts_with("# my settings\nmodel = \"gpt-5\""));
        assert!(text.contains("[mcp_servers.latte-books]"));

        assistant.disconnect().unwrap();
        assert_eq!(std::fs::read_to_string(&config).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ChatGPT's desktop app reads Codex's config, so the one entry is for both.
    #[test]
    fn chatgpt_is_connected_through_codex() {
        assert_eq!(Kind::Codex.name(), "ChatGPT Codex");
        let codex = all().into_iter().find(|a| a.kind == Kind::Codex);
        if let Some(codex) = codex {
            assert!(codex.config.ends_with("config.toml"));
        }
    }

    #[test]
    fn a_missing_config_is_made() {
        let dir = temp_dir("new");
        let assistant = Assistant {
            kind: Kind::ClaudeCode,
            config: dir.join(".claude.json"),
            found: true,
        };
        assistant.connect(Path::new("latte-mcp")).unwrap();
        let value: Value =
            serde_json::from_str(&std::fs::read_to_string(&assistant.config).unwrap()).unwrap();
        assert_eq!(value["mcpServers"][ENTRY]["type"], "stdio");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn claude_openai_and_google_come_first() {
        let kinds: Vec<Kind> = all().into_iter().map(|a| a.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::ClaudeDesktop,
                Kind::ClaudeCode,
                Kind::Codex,
                Kind::Antigravity,
                Kind::Cursor,
                Kind::VsCode,
                Kind::Hermes,
                Kind::OpenCode,
                Kind::Pi,
                Kind::Zed,
            ]
        );
    }

    /// Every assistant's entry, in its own file and shape.
    #[test]
    fn each_assistant_gets_its_own_entry() {
        let dir = temp_dir("shapes");
        let server = dir.join("latte-mcp");
        let command = server.to_string_lossy().to_string();
        let plain = json!({ "command": command, "args": [] });
        let cases = [
            (Kind::Cursor, json!({ "mcpServers": { ENTRY: plain } })),
            (Kind::Antigravity, json!({ "mcpServers": { ENTRY: plain } })),
            (Kind::Pi, json!({ "mcpServers": { ENTRY: plain } })),
            (Kind::Zed, json!({ "context_servers": { ENTRY: plain } })),
            (
                Kind::VsCode,
                json!({ "mcpServers": { ENTRY: {
                    "type": "stdio", "command": command, "args": [], "tools": ["*"]
                } } }),
            ),
            (
                Kind::OpenCode,
                json!({ "mcp": { ENTRY: { "type": "local", "command": [command] } } }),
            ),
        ];
        for (kind, expected) in cases {
            let assistant = Assistant {
                kind,
                config: dir.join(format!("{kind:?}")).join("config.json"),
                found: true,
            };
            assistant.connect(&server).unwrap();
            let text = std::fs::read_to_string(&assistant.config).unwrap();
            let value: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value, expected, "{kind:?}");
            assert_eq!(assistant.connected_to().as_ref(), Some(&server));
            assistant.disconnect().unwrap();
            assert!(!assistant.is_connected());
        }
        let hermes = Assistant {
            kind: Kind::Hermes,
            config: dir.join("config.yaml"),
            found: true,
        };
        hermes.connect(&server).unwrap();
        assert_eq!(hermes.connected_to(), Some(server));
        hermes.disconnect().unwrap();
        assert!(!hermes.is_connected());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_that_isnt_valid_is_left() {
        let dir = temp_dir("invalid");
        for (kind, text) in [(Kind::Zed, "{ \"a\": "), (Kind::Hermes, "a: [\n")] {
            let assistant = Assistant {
                kind,
                config: dir.join("config"),
                found: true,
            };
            std::fs::write(&assistant.config, text).unwrap();
            let error = assistant.connect(Path::new("latte-mcp")).unwrap_err();
            assert!(error.ends_with("so it was left as it is"), "{error}");
            assert_eq!(std::fs::read_to_string(&assistant.config).unwrap(), text);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opencodes_config_is_the_one_with_the_entry() {
        let dir = temp_dir("opencode");
        let (json, jsonc) = (dir.join("opencode.json"), dir.join("opencode.jsonc"));
        assert_eq!(opencode_config(&dir), json);
        std::fs::write(&jsonc, "{}").unwrap();
        assert_eq!(opencode_config(&dir), jsonc);
        std::fs::write(&json, r#"{"mcp":{"latte-books":{"command":["x"]}}}"#).unwrap();
        assert_eq!(opencode_config(&dir), json);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Hermes' config may hold keys, and a config may be a link into a dotfiles folder.
    #[cfg(unix)]
    #[test]
    fn a_private_linked_config_stays_private_and_linked() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("linked");
        let (real, link) = (dir.join("real.yaml"), dir.join("config.yaml"));
        std::fs::write(&real, "model: a\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let hermes = Assistant {
            kind: Kind::Hermes,
            config: link.clone(),
            found: true,
        };
        hermes.connect(Path::new("latte-mcp")).unwrap();
        assert!(link.is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains(ENTRY));
        let mode = std::fs::metadata(&real).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
