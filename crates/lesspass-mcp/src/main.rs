//! `lesspass-mcp` — stdio Model Context Protocol server for LessPass Native.

use std::process::ExitCode;

const HELP: &str = "\
lesspass-mcp — Model Context Protocol (stdio) server for LessPass Native

USAGE:
    lesspass-mcp            Run the MCP server on stdin/stdout (for MCP clients)
    lesspass-mcp --help     Show this help
    lesspass-mcp --version  Print the version

MCP client configuration (example):
    {
      \"mcpServers\": {
        \"lesspass\": { \"command\": \"lesspass-mcp\" }
      }
    }

Tools:
    generate_password   Derive a deterministic LessPass v2 password
    algorithm_info      Describe the derivation (KDF, salt, character sets, limits)
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--help" | "-h") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("lesspass-mcp {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("lesspass-mcp: unknown argument \"{other}\" (try --help)");
            ExitCode::from(2)
        }
        None => match lesspass_mcp::run_stdio() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("lesspass-mcp: {err}");
                ExitCode::FAILURE
            }
        },
    }
}
