//! Model Context Protocol (MCP) server over stdio for LessPass Native.
//!
//! Implements the newline-delimited JSON-RPC 2.0 transport used by MCP stdio clients
//! (Claude Desktop, Claude Code, Cursor, etc.) and exposes two tools:
//!
//! - `generate_password` — deterministic LessPass v2 password generation.
//! - `algorithm_info` — static description of the LessPass v2 derivation.
//!
//! The server is stateless and never writes secrets anywhere except the tool response
//! sent over stdout.

use std::io::{self, BufRead, Write};

use lesspass_core::{Profile, generate};
use serde::Deserialize;
use serde_json::{Value, json};

/// Server name reported in `initialize`.
pub const SERVER_NAME: &str = "lesspass-native";
/// Server version reported in `initialize` and `--version`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Latest MCP protocol revision implemented here.
pub const LATEST_PROTOCOL_VERSION: &str = "2025-06-18";
/// Protocol revisions this server can speak.
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];

const JSONRPC_PARSE_ERROR: i64 = -32700;
const JSONRPC_INVALID_REQUEST: i64 = -32600;
const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
const JSONRPC_INVALID_PARAMS: i64 = -32602;
const JSONRPC_INTERNAL_ERROR: i64 = -32603;

const INSTRUCTIONS: &str = "LessPass Native is a stateless deterministic password generator. \
Call generate_password with the same site, login, master_password, length, counter and character \
classes any time to derive the same password again; nothing is stored. For a new password, \
increment counter.";

#[derive(Debug, Deserialize)]
struct GenerateArgs {
    site: String,
    login: String,
    master_password: String,
    length: Option<i64>,
    counter: Option<i64>,
    lowercase: Option<bool>,
    uppercase: Option<bool>,
    digits: Option<bool>,
    symbols: Option<bool>,
}

/// Handle one parsed JSON-RPC message.
///
/// Returns `None` for notifications (messages without an `id`), which never get a response.
pub fn handle_message(message: &Value) -> Option<Value> {
    let object = match message.as_object() {
        Some(object) => object,
        None => {
            return Some(error_response(
                Value::Null,
                JSONRPC_INVALID_REQUEST,
                "Invalid Request: expected a JSON-RPC object",
            ));
        }
    };

    let has_id = object.contains_key("id");
    let id = object.get("id").cloned().unwrap_or(Value::Null);

    // JSON-RPC notifications never receive any response, even when malformed.
    if !has_id {
        if let Some(method) = object.get("method").and_then(Value::as_str) {
            // `notifications/initialized` and `notifications/cancelled` need no work.
            let _ = method;
        }
        return None;
    }

    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(error_response(
            id,
            JSONRPC_INVALID_REQUEST,
            "Invalid Request: jsonrpc must be \"2.0\"",
        ));
    }

    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return Some(error_response(
            id,
            JSONRPC_INVALID_REQUEST,
            "Invalid Request: missing method",
        ));
    };

    let params = object.get("params").cloned().unwrap_or(Value::Null);

    let result = match method {
        "initialize" => initialize_result(&params),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => call_tool(&params),
        _ => Err((
            JSONRPC_METHOD_NOT_FOUND,
            format!("Method not found: {method}"),
        )),
    };

    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error_response(id, code, message),
    })
}

/// Run the newline-delimited stdio server loop until stdin closes.
pub fn run_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Value>(line) {
            Ok(message) => handle_message(&message),
            Err(err) => Some(error_response(
                Value::Null,
                JSONRPC_PARSE_ERROR,
                format!("Parse error: {err}"),
            )),
        };

        if let Some(response) = response {
            serde_json::to_writer(&mut out, &response)?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }

    Ok(())
}

fn initialize_result(params: &Value) -> Result<Value, (i64, String)> {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(LATEST_PROTOCOL_VERSION);
    let protocol_version = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        LATEST_PROTOCOL_VERSION
    };

    Ok(json!({
        "protocolVersion": protocol_version,
        "capabilities": {
            "tools": { "listChanged": false }
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": SERVER_VERSION
        },
        "instructions": INSTRUCTIONS
    }))
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "generate_password",
            "title": "Generate LessPass password",
            "description": "Derive a deterministic LessPass v2 password from site, login, master password and options. Same inputs always produce the same password; nothing is stored or sent anywhere.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "site": {
                        "type": "string",
                        "description": "Site identifier, e.g. \"example.org\". Used verbatim in the salt."
                    },
                    "login": {
                        "type": "string",
                        "description": "Login or email used for the account. Used verbatim in the salt (may be empty)."
                    },
                    "master_password": {
                        "type": "string",
                        "description": "Your LessPass master password. Used only for the local key derivation."
                    },
                    "length": {
                        "type": "integer",
                        "minimum": 6,
                        "maximum": 35,
                        "default": 16,
                        "description": "Password length (6-35, default 16)."
                    },
                    "counter": {
                        "type": "integer",
                        "minimum": 1,
                        "default": 1,
                        "description": "Password counter (default 1). Increment to get a new password for the same site/login."
                    },
                    "lowercase": {
                        "type": "boolean",
                        "default": true,
                        "description": "Include lowercase letters a-z."
                    },
                    "uppercase": {
                        "type": "boolean",
                        "default": true,
                        "description": "Include uppercase letters A-Z."
                    },
                    "digits": {
                        "type": "boolean",
                        "default": true,
                        "description": "Include digits 0-9."
                    },
                    "symbols": {
                        "type": "boolean",
                        "default": true,
                        "description": "Include symbols."
                    }
                },
                "required": ["site", "login", "master_password"],
                "additionalProperties": false
            }
        },
        {
            "name": "algorithm_info",
            "title": "LessPass v2 algorithm info",
            "description": "Describe the LessPass v2 derivation this server uses: KDF, iterations, salt format, character sets and limits.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        }
    ])
}

fn call_tool(params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((JSONRPC_INVALID_PARAMS, "Invalid params: missing tool name".to_string()))?;
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    match name {
        "generate_password" => Ok(generate_password_tool(arguments)),
        "algorithm_info" => Ok(algorithm_info_tool()),
        other => Err((
            JSONRPC_INVALID_PARAMS,
            format!("Invalid params: unknown tool \"{other}\""),
        )),
    }
}

fn generate_password_tool(arguments: Value) -> Value {
    let args: GenerateArgs = match serde_json::from_value(arguments) {
        Ok(args) => args,
        Err(err) => return tool_error(format!("Invalid arguments: {err}")),
    };

    let length = match args.length {
        Some(value) if (i64::from(lesspass_core::MIN_LENGTH)..=i64::from(lesspass_core::MAX_LENGTH)).contains(&value) => {
            value as u8
        }
        Some(value) => {
            return tool_error(format!(
                "Invalid arguments: length must be between {} and {} (got {value})",
                lesspass_core::MIN_LENGTH,
                lesspass_core::MAX_LENGTH
            ));
        }
        None => lesspass_core::DEFAULT_LENGTH,
    };

    let counter = match args.counter {
        Some(value) if (1..=i64::from(u32::MAX)).contains(&value) => value as u32,
        Some(value) => {
            return tool_error(format!(
                "Invalid arguments: counter must be at least 1 (got {value})"
            ));
        }
        None => lesspass_core::DEFAULT_COUNTER,
    };

    let profile = Profile {
        site: args.site,
        login: args.login,
        length,
        counter,
        lowercase: args.lowercase.unwrap_or(true),
        uppercase: args.uppercase.unwrap_or(true),
        digits: args.digits.unwrap_or(true),
        symbols: args.symbols.unwrap_or(true),
    };

    match generate(&profile, &args.master_password) {
        Ok(password) => json!({
            "content": [{ "type": "text", "text": password }],
            "isError": false
        }),
        Err(err) => tool_error(err.to_string()),
    }
}

fn algorithm_info_tool() -> Value {
    let info = json!({
        "name": "LessPass v2",
        "kdf": "PBKDF2-HMAC-SHA256",
        "iterations": lesspass_core::ITERATIONS,
        "key_length_bytes": lesspass_core::KEY_LEN,
        "salt_format": "site + login + lowercase hexadecimal counter (no leading zeros)",
        "length": { "min": lesspass_core::MIN_LENGTH, "max": lesspass_core::MAX_LENGTH, "default": lesspass_core::DEFAULT_LENGTH },
        "counter": { "min": 1, "default": lesspass_core::DEFAULT_COUNTER },
        "character_sets": {
            "lowercase": lesspass_core::LOWERCASE,
            "uppercase": lesspass_core::UPPERCASE,
            "digits": lesspass_core::DIGITS,
            "symbols": lesspass_core::SYMBOLS
        },
        "compatible_with": "lesspass/lesspass v2"
    });

    json!({
        "content": [{
            "type": "text",
            "text": serde_json::to_string_pretty(&info).unwrap_or_else(|_| info.to_string())
        }],
        "isError": false
    })
}

fn tool_error(message: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": message.into() }],
        "isError": true
    })
}

fn error_response(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

// Keep the internal-error constant available to future handlers without dead-code warnings.
#[allow(dead_code)]
const _INTERNAL_ERROR: i64 = JSONRPC_INTERNAL_ERROR;
