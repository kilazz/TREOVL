//! Minimal Model Context Protocol server over stdio.
//!
//! It speaks the classic JSON-RPC lines: initialize / ping / tools/list /
//! tools/call. Every tool runs one of TREOVL's own commands as a child process
//! and returns its stdout as text. All tools are read-only: no MCP tool writes
//! to disk. Paths are fenced to the game root and the folders given on the
//! command line, and the canonical path is passed to the child process.

use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Tool {
    name: &'static str,
    description: &'static str,
    command: &'static str,
    argument: Option<&'static str>,
    path_argument: bool,
}

static TOOLS: &[Tool] = &[
    Tool {
        name: "inspect_map",
        description: "Inspect an Overlord OMP map: title, entity count and player start.",
        command: "inspect-map",
        argument: Some("level"),
        path_argument: true,
    },
    Tool {
        name: "inspect_save",
        description: "Inspect a save slot and print its meta values.",
        command: "inspect-save",
        argument: Some("slot"),
        path_argument: true,
    },
    Tool {
        name: "inspect_ui_layout",
        description: "Inspect an Overlord I window layout control tree.",
        command: "inspect-ui-layout",
        argument: Some("chunk"),
        path_argument: true,
    },
    Tool {
        name: "lua_api",
        description: "Search the imported catalogue of Overlord I script functions.",
        command: "lua-api",
        argument: Some("name"),
        path_argument: false,
    },
    Tool {
        name: "parse_sheet",
        description: "Read a SpreadsheetML workbook and print rows as JSON.",
        command: "parse-sheet",
        argument: Some("file"),
        path_argument: true,
    },
    Tool {
        name: "list_commands",
        description: "List every TREOVL CLI command.",
        command: "--help",
        argument: None,
        path_argument: false,
    },
];

pub struct Server {
    roots: Vec<PathBuf>,
}

impl Server {
    pub fn new(game_root: &Path, work: Option<&Path>, read: &[PathBuf]) -> Result<Self> {
        if !game_root.is_dir() {
            bail!("game root is not a directory: {}", game_root.display());
        }
        let mut roots = vec![game_root.to_path_buf()];
        if let Some(work) = work {
            roots.push(work.to_path_buf());
        }
        roots.extend(read.iter().cloned());
        let roots: Vec<_> = roots
            .into_iter()
            .filter_map(|path| path.canonicalize().ok())
            .collect();
        if roots.is_empty() {
            bail!("no readable root folders");
        }
        Ok(Self { roots })
    }

    /// Return the canonical path when it lies under one of the fenced roots.
    ///
    /// The canonical path — not the caller's spelling — is passed to the child
    /// process, so `..` components and symlinks pointing outside the fence
    /// cannot be re-resolved after the check.
    fn canonical_under_root(&self, path: &str) -> Option<PathBuf> {
        if path.is_empty() || path.contains(';') || path.chars().any(char::is_control) {
            return None;
        }
        let candidate = Path::new(path);
        let absolute = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            std::env::current_dir().ok()?.join(candidate)
        };
        // A symlink could point inside the fence at check time and be swapped
        // before the child opens the path. Refuse reparse points outright.
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            let attrs = absolute.symlink_metadata().ok()?.file_attributes();
            if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return None;
            }
        }
        let canonical = absolute.canonicalize().ok()?;
        self.roots
            .iter()
            .any(|root| canonical.starts_with(root))
            .then_some(canonical)
    }

    fn tools(&self) -> Value {
        let tools: Vec<Value> = TOOLS
            .iter()
            .map(|tool| {
                let properties = match tool.argument {
                    Some(name) => json!({ name: { "type": "string" } }),
                    None => json!({}),
                };
                let required = match tool.argument {
                    Some(name) => vec![Value::String(name.to_string())],
                    None => vec![],
                };
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "inputSchema": {
                        "type": "object",
                        "properties": properties,
                        "required": required,
                    }
                })
            })
            .collect();
        json!({ "tools": tools })
    }

    fn run_tool(&self, name: &str, arguments: &Value) -> Result<Value> {
        let tool = TOOLS
            .iter()
            .find(|tool| tool.name == name)
            .ok_or_else(|| anyhow::anyhow!("unknown tool: {name}"))?;
        let mut args = vec![tool.command.to_string()];
        if let Some(argument) = tool.argument {
            let value = arguments
                .get(argument)
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing argument: {argument}"))?;
            if tool.path_argument {
                let canonical = self.canonical_under_root(value).ok_or_else(|| {
                    anyhow::anyhow!("path is outside the fenced folders: {value}")
                })?;
                args.push(canonical.to_string_lossy().into_owned());
            } else {
                args.push(value.to_string());
            }
        }
        let exe = std::env::current_exe()?;
        let output = Command::new(exe).args(&args).output()?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        Ok(json!({
            "content": [{ "type": "text", "text": text }],
            "isError": !output.status.success(),
            "stderr": stderr,
        }))
    }

    fn handle(&self, request: &Value) -> Value {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let invalid_id = request.get("id").is_some()
            && !matches!(id, Value::Number(_) | Value::String(_) | Value::Null);
        if invalid_id {
            return json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32600, "message": "Invalid Request" }
            });
        }
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        if method.starts_with("notifications/") {
            return Value::Null;
        }
        let result = match method {
            "initialize" => Some(json!({
                "protocolVersion": "2025-11-25",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "treovl", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Paths must lie under the game root or a folder given to serve. Results are command stdout."
            })),
            "ping" => Some(json!({})),
            "tools/list" => Some(self.tools()),
            "tools/call" => {
                let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match self.run_tool(name, &arguments) {
                    Ok(result) => Some(result),
                    Err(error) => {
                        return json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": { "code": -32000, "message": error.to_string() }
                        });
                    }
                }
            }
            _ => {
                return json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": "Method not found" }
                });
            }
        };
        match result {
            Some(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            None => Value::Null,
        }
    }

    pub fn serve(&self) -> Result<()> {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout().lock();
        for line in stdin.lock().lines() {
            let line = line?;
            let line = line.trim_start_matches('\u{feff}').trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            let request: Value = match serde_json::from_str(line) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("[mcp] invalid JSON: {error}");
                    continue;
                }
            };
            let response = self.handle(&request);
            if response.is_null() {
                continue;
            }
            let mut text = serde_json::to_string(&response)?;
            text.push('\n');
            stdout.write_all(text.as_bytes())?;
            stdout.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_has_the_expected_shape() {
        let server = Server {
            roots: vec![std::env::current_dir().unwrap()],
        };
        let list = server.tools();
        assert!(
            list["tools"]
                .as_array()
                .is_some_and(|tools| tools.len() >= 5)
        );
        assert_eq!(list["tools"][0]["name"], "inspect_map");
        assert!(
            list["tools"]
                .as_array()
                .unwrap()
                .iter()
                .all(|tool| tool["name"] != "rewrite_cell"),
            "MCP must not expose write tools"
        );
    }

    #[test]
    fn canonical_path_is_returned_for_an_allowed_file() {
        let root = std::env::current_dir().unwrap().canonicalize().unwrap();
        let server = Server {
            roots: vec![root.clone()],
        };
        let canonical = server.canonical_under_root("Cargo.toml").unwrap();
        assert!(canonical.is_absolute());
        assert!(canonical.starts_with(&root));
    }

    #[test]
    fn dotdot_and_control_characters_are_refused() {
        let server = Server {
            roots: vec![std::env::current_dir().unwrap().canonicalize().unwrap()],
        };
        assert!(server.canonical_under_root("../outside").is_none());
        assert!(
            server
                .canonical_under_root("tests\0data_files.rs")
                .is_none()
        );
        assert!(
            server
                .canonical_under_root("tests/data_files.rs;other")
                .is_none()
        );
        assert!(server.canonical_under_root("").is_none());
    }

    #[test]
    fn unknown_method_is_reported() {
        let server = Server {
            roots: vec![std::env::current_dir().unwrap()],
        };
        let request = json!({"jsonrpc":"2.0","id":7,"method":"nope"});
        let response = server.handle(&request);
        assert_eq!(response["error"]["code"], -32601);
        assert_eq!(response["id"], 7);
    }

    #[test]
    fn path_outside_the_fence_is_refused() {
        let server = Server {
            roots: vec![std::env::temp_dir().canonicalize().unwrap()],
        };
        assert!(
            server
                .canonical_under_root("C:\\Windows\\System32\\nope")
                .is_none()
        );
    }
}
