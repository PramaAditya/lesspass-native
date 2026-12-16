use lesspass_mcp::{
    LATEST_PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION, handle_message,
};
use serde_json::{Value, json};

fn request(id: i64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn initialize_negotiates_protocol_and_reports_tools_capability() {
    let response = handle_message(&request(
        1,
        "initialize",
        json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }),
    ))
    .expect("initialize must respond");

    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 1);
    assert_eq!(response["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(response["result"]["serverInfo"]["name"], SERVER_NAME);
    assert_eq!(response["result"]["serverInfo"]["version"], SERVER_VERSION);
    assert!(response["result"]["capabilities"]["tools"].is_object());
    assert!(response["result"]["instructions"].as_str().is_some_and(|s| !s.is_empty()));
}

#[test]
fn initialize_falls_back_to_latest_for_unknown_protocol_version() {
    let response = handle_message(&request(
        2,
        "initialize",
        json!({ "protocolVersion": "1999-01-01" }),
    ))
    .unwrap();
    assert_eq!(response["result"]["protocolVersion"], LATEST_PROTOCOL_VERSION);
}

#[test]
fn notifications_receive_no_response() {
    let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert!(handle_message(&notification).is_none());
}

#[test]
fn tools_list_advertises_generate_password_and_algorithm_info() {
    let response = handle_message(&request(3, "tools/list", json!({}))).unwrap();
    let tools = response["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(names.contains(&"generate_password"));
    assert!(names.contains(&"algorithm_info"));

    let generate = tools.iter().find(|t| t["name"] == "generate_password").unwrap();
    let schema = &generate["inputSchema"];
    assert_eq!(schema["type"], "object");
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(required, vec!["site", "login", "master_password"]);
    assert_eq!(schema["properties"]["length"]["minimum"], 6);
    assert_eq!(schema["properties"]["length"]["maximum"], 35);
}

#[test]
fn generate_password_matches_reference_lesspass_vector() {
    let response = handle_message(&request(
        4,
        "tools/call",
        json!({
            "name": "generate_password",
            "arguments": {
                "site": "example.org",
                "login": "contact@example.org",
                "master_password": "password"
            }
        }),
    ))
    .unwrap();

    assert_eq!(response["result"]["isError"], false);
    assert_eq!(
        response["result"]["content"][0]["text"],
        "WHLpUL)e00[iHR+w"
    );
}

#[test]
fn generate_password_honours_explicit_options() {
    let response = handle_message(&request(
        5,
        "tools/call",
        json!({
            "name": "generate_password",
            "arguments": {
                "site": "example.org",
                "login": "contact@example.org",
                "master_password": "password",
                "length": 14,
                "counter": 2,
                "symbols": false
            }
        }),
    ))
    .unwrap();

    assert_eq!(response["result"]["isError"], false);
    assert_eq!(response["result"]["content"][0]["text"], "MBAsB7b1Prt8Sl");
}

#[test]
fn generate_password_reports_invalid_options_as_tool_errors() {
    let response = handle_message(&request(
        6,
        "tools/call",
        json!({
            "name": "generate_password",
            "arguments": {
                "site": "example.org",
                "login": "login",
                "master_password": "password",
                "length": 99
            }
        }),
    ))
    .unwrap();

    assert_eq!(response["result"]["isError"], true);
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("length")
    );

    let no_classes = handle_message(&request(
        7,
        "tools/call",
        json!({
            "name": "generate_password",
            "arguments": {
                "site": "example.org",
                "login": "login",
                "master_password": "password",
                "lowercase": false,
                "uppercase": false,
                "digits": false,
                "symbols": false
            }
        }),
    ))
    .unwrap();
    assert_eq!(no_classes["result"]["isError"], true);
}

#[test]
fn generate_password_reports_missing_required_argument_as_tool_error() {
    let response = handle_message(&request(
        8,
        "tools/call",
        json!({ "name": "generate_password", "arguments": { "site": "example.org" } }),
    ))
    .unwrap();
    assert_eq!(response["result"]["isError"], true);
}

#[test]
fn unknown_tool_is_invalid_params_error() {
    let response = handle_message(&request(
        9,
        "tools/call",
        json!({ "name": "nope", "arguments": {} }),
    ))
    .unwrap();
    assert_eq!(response["error"]["code"], -32602);
}

#[test]
fn unknown_method_is_method_not_found_error() {
    let response = handle_message(&request(10, "does/not/exist", json!({}))).unwrap();
    assert_eq!(response["error"]["code"], -32601);
    assert_eq!(response["id"], 10);
}

#[test]
fn ping_returns_empty_object() {
    let response = handle_message(&request(11, "ping", json!({}))).unwrap();
    assert_eq!(response["result"], json!({}));
}

#[test]
fn algorithm_info_describes_lesspass_v2() {
    let response = handle_message(&request(
        12,
        "tools/call",
        json!({ "name": "algorithm_info", "arguments": {} }),
    ))
    .unwrap();
    assert_eq!(response["result"]["isError"], false);
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    let info: Value = serde_json::from_str(text).unwrap();
    assert_eq!(info["kdf"], "PBKDF2-HMAC-SHA256");
    assert_eq!(info["iterations"], 100000);
    assert_eq!(info["length"]["min"], 6);
    assert_eq!(info["length"]["max"], 35);
}
