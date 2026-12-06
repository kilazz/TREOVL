//! Minimal Model Context Protocol server over stdio.
//!
//! It speaks the classic JSON-RPC lines: initialize / ping / tools/list /
//! tools/call. Every tool runs one of TREOVL's own commands as a child process
//! and returns its stdout as text. Paths are fenced to the game root and the
//! folders given on the command line.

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
        name: "rewrite_cell",
        description: "Rewrite one cell of a SpreadsheetML workbook, byte-exact for the rest.",
        command: "rewrite-cell",
        argument: None,
        path_argument: false,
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

    fn allows(&self, path: &str) -> bool {
        if path.contains(';') {
            return false;
        }
        let candidate = Path::new(path);
        let absolute = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(candidate)
        };
        let Ok(canonical) = absolute.canonicalize() else {
            return false;
        };
        self.roots.iter().any(|root| canonical.starts_with(root))
    }

    fn tools(&self) -> Value {
        let tools: Vec<Value> = TOOLS
            .iter()
            .map(|tool| {
                let (properties, required) = if tool.name == "rewrite_cell" {
                    (
                        json!({
                            "file": { "type": "string" },
                            "row": { "type": "integer", "minimum": 0 },
                            "column": { "type": "integer", "minimum": 0 },
                            "text": { "type": "string" },
                        }),
                        vec![
                            Value::String("file".into()),
                            Value::String("row".into()),
                            Value::String("column".into()),
                            Value::String("text".into()),
                        ],
                    )
                } else {
                    let properties = match tool.argument {
                        Some(name) => json!({ name: { "type": "string" } }),
                        None => json!({}),
                    };
                    let required = match tool.argument {
                        Some(name) => vec![Value::String(name.to_string())],
                        None => vec![],
                    };
                    (properties, required)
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
        if tool.name == "rewrite_cell" {
            let file = arguments
                .get("file")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing argument: file"))?;
            if !self.allows(file) {
                bail!("path is outside the fenced folders: {file}");
            }
            args.push(file.to_string());
            let row = arguments
                .get("row")
                .and_then(Value::as_u64)
                .ok_or_else(|| anyhow::anyhow!("missing argument: row"))?;
            let column = arguments
                .get("column")
                .and_then(Value::as_u64)
                .ok_or_else(|| anyhow::anyhow!("missing argument: column"))?;
            let text = arguments
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing argument: text"))?;
            args.push(row.to_string());
            args.push(column.to_string());
            args.push(text.to_string());
        }
        if let Some(argument) = tool.argument {
            let value = arguments
                .get(argument)
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing argument: {argument}"))?;
            if tool.path_argument && !self.allows(value) {
                bail!("path is outside the fenced folders: {value}");
            }
            args.push(value.to_string());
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
                "capabilities": { "tools": {}, "resources": {} },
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
        assert!(!server.allows("C:\\Windows\\System32\\nope"));
    }
}
