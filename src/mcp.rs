use std::io::{self, BufRead, Write};
use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::commands::{search as search_cmd, show};
use crate::context;
use crate::repo::Repo;
use crate::search;

pub fn serve(repo: &Repo) -> Result<()> {
    let stdin = io::stdin();
    let mut input = io::BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut output = io::BufWriter::new(stdout.lock());
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("corpus mcp: JSON invalide: {err}");
                write_response(
                    &mut output,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": { "code": -32700, "message": "Parse error" }
                    }),
                )?;
                continue;
            }
        };
        let id = message.get("id").cloned();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            if let Some(id) = id {
                write_response(
                    &mut output,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32600, "message": "Invalid Request" }
                    }),
                )?;
            }
            continue;
        };
        // Une notification (sans id) ne reçoit aucune réponse.
        let Some(id) = id else {
            continue;
        };
        let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
        let outcome: std::result::Result<Value, (i64, String)> = match method {
            "initialize" => Ok(initialize_result(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tools_list()),
            "tools/call" => call_tool(repo, &params),
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        let response = match outcome {
            Ok(result) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        };
        write_response(&mut output, &response)?;
    }
    Ok(())
}

fn write_response(output: &mut impl Write, value: &Value) -> Result<()> {
    writeln!(output, "{value}")?;
    output.flush()?;
    Ok(())
}

fn initialize_result(params: &Value) -> Value {
    let version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("2024-11-05");
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": {
            "name": "corpus",
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": "Corpus central en lecture seule : context, search, show."
    })
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "context",
                "description": "Paquet de contexte court d'un projet ou d'une spec (sans corps de doc).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "target": {
                            "type": "string",
                            "description": "S-nnnn, I-nnnn ou slug de projet"
                        },
                        "here": {
                            "type": "boolean",
                            "description": "Déduire le projet du dossier courant"
                        },
                        "path": {
                            "type": "string",
                            "description": "Dossier d'un clone pour déduire le projet"
                        }
                    },
                    "additionalProperties": false
                }
            },
            {
                "name": "search",
                "description": "Recherche insensible à la casse dans docs, specs, domaines et idées.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "Terme recherché"
                        }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }
            },
            {
                "name": "show",
                "description": "Affiche un document par identifiant (I-nnnn, S-nnnn) ou slug.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": {
                            "type": "string",
                            "description": "Identifiant ou slug du document"
                        }
                    },
                    "required": ["id"],
                    "additionalProperties": false
                }
            }
        ]
    })
}

fn call_tool(repo: &Repo, params: &Value) -> std::result::Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "missing tool name".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    match name {
        "context" => Ok(tool_context(repo, &args)),
        "search" => Ok(tool_search(repo, &args)),
        "show" => Ok(tool_show(repo, &args)),
        _ => Err((-32602, format!("unknown tool: {name}"))),
    }
}

fn tool_context(repo: &Repo, args: &Value) -> Value {
    let target = args.get("target").and_then(Value::as_str);
    let here = args.get("here").and_then(Value::as_bool).unwrap_or(false);
    let path = args.get("path").and_then(Value::as_str);
    let built = if let Some(target) = target {
        context::build(repo, Some(target), false)
    } else if let Some(path) = path {
        context::project_for_dir(repo, Path::new(path))
            .and_then(|projet| context::build_for_project(repo, &projet))
    } else if here {
        context::build(repo, None, true)
    } else {
        Err(anyhow!("préciser `target`, `path` ou `here`"))
    };
    match built {
        Ok(packet) => text_result(context::render_markdown(&packet)),
        Err(err) => error_result(&err),
    }
}

fn tool_search(repo: &Repo, args: &Value) -> Value {
    let Some(query) = args.get("query").and_then(Value::as_str) else {
        return error_result(&anyhow!("champ `query` requis"));
    };
    let termes = vec![query.to_string()];
    match search::search(repo, &termes) {
        Ok(hits) => text_result(search_cmd::render_human(&hits)),
        Err(err) => error_result(&err),
    }
}

fn tool_show(repo: &Repo, args: &Value) -> Value {
    let Some(id) = args.get("id").and_then(Value::as_str) else {
        return error_result(&anyhow!("champ `id` requis"));
    };
    match show::output(repo, id, false) {
        Ok(text) => text_result(text),
        Err(err) => error_result(&err),
    }
}

fn text_result(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}

fn error_result(err: &anyhow::Error) -> Value {
    json!({
        "content": [{ "type": "text", "text": format!("{err:#}") }],
        "isError": true
    })
}
