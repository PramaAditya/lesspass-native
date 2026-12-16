<p align="center">
  <img src="assets/icon-128.png" width="96" height="96" alt="LessPass Native icon: a white key on a Rust-orange rounded square">
</p>

<h1 align="center">LessPass Native</h1>

<p align="center">
  <b>Standalone LessPass v2 desktop app for Windows, Linux, and macOS — built with Rune, with a built-in MCP server for AI agents.</b>
  <br>
  Deterministic passwords computed locally with PBKDF2-HMAC-SHA256. Nothing stored, nothing synced, nothing sent anywhere.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/UI-Rune%20(Rust)-CE422B?style=flat-square" alt="Built with Rune">
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square" alt="Platforms: Windows, Linux, macOS">
  <img src="https://img.shields.io/badge/algorithm-LessPass%20v2-blueviolet?style=flat-square" alt="LessPass v2">
  <img src="https://img.shields.io/badge/MCP-stdio%20server-10b981?style=flat-square" alt="MCP server included">
  <img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" alt="GPL-3.0 License">
</p>

<p align="center">
  <img src="assets/screenshot.png" width="460" alt="LessPass Native window showing a generated password for example.org">
</p>

---

## What it is

LessPass Native is a small, native desktop companion to [LessPass](https://github.com/lesspass/lesspass): type your site, login, and master password, and it derives the same deterministic password the LessPass v2 algorithm produces everywhere else. No browser extension, no toolbar popup, no cloud, no account.

It ships as one workspace with three pieces:

| Piece | What it does |
| :--- | :--- |
| **`lesspass-native`** | The Rune desktop app (Windows, Linux, macOS) with keyboard-first form, length/counter steppers, character-class toggles, master-password reveal, and secure clipboard copy. |
| **`lesspass-mcp`** | A dependency-light stdio Model Context Protocol (MCP) server exposing `generate_password` and `algorithm_info` so AI agents can derive LessPass passwords on request. |
| **`lesspass-core`** | Pure-Rust LessPass v2 implementation (PBKDF2-HMAC-SHA256 + arbitrary-precision entropy division), shared by the app and MCP server. |

## Features

- **Native Rune UI** — GPU-rendered Rust app that builds for Windows, Linux, and macOS from the same source, with built-in accessibility and headless snapshot tooling.
- **Byte-for-byte LessPass v2** — PBKDF2-HMAC-SHA256, `100,000` iterations, `32`-byte key, salt `site + login + lowercase_hex(counter)`, and the official character sets. Tested against reference vectors from `lesspass/lesspass`.
- **Everything you need on screen** — Site, Login, Master password (masked, reveal toggle), length `6–35`, counter, and `Lowercase`, `Uppercase`, `Digits`, `Symbols` toggles. `Enter` generates; `Tab` walks the controls.
- **Secrets stay local** — nothing is written to disk or the network. The master password is never persisted. Copying uses Rune's secret clipboard write, which clears the password from the clipboard after 30 seconds if it is still unchanged.
- **MCP support** — run the bundled `lesspass-mcp` binary as an MCP stdio server. Two tools: `generate_password` (all LessPass options, defaults `length=16`, `counter=1`, all classes on) and `algorithm_info`.
- **Zero telemetry** — no analytics, no update pings, no network code in any crate.

## Desktop integration

LessPass Native behaves like a regular native app on all three platforms:

| Platform | What you get |
| :--- | :--- |
| **Windows** | Taskbar button and Alt+Tab entry with the Rust-orange key icon (set before the window opens, so it works from `cargo run` too), a Win32 menu bar with **Password** and **File**, and a notification-area tray icon with *Show* / *Quit*. |
| **macOS** | Regular Dock app with its icon, the native menu bar (standard App/Edit/Window menus plus a **Password** menu), and a menu-bar status item using the tinted key template. |
| **Linux** | Window icon on X11/Wayland, global menu export over D-Bus where the desktop supports it (KDE Plasma, etc.), and a StatusNotifier tray icon. |

Menus and shortcuts:

- **Password › Generate Password** — `Ctrl+Enter` (`⌘↩` on macOS)
- **Password › Copy Password** — `Shift+Ctrl+C` (`⇧⌘C` on macOS)
- **File › Quit LessPass Native** — `Ctrl+Q` on Windows/Linux (macOS uses the standard app-menu Quit with `⌘Q`)

The tray/status icon opens/focuses the window on primary click and offers *Show* and *Quit* in its menu. Closing the window still quits the app, so the tray is a quick-access surface while the app runs rather than a background daemon. On Linux without a StatusNotifier host the tray simply reports unavailable and the app keeps running; headless snapshot runs (`--snap`, `--script`, etc.) skip the tray entirely.

## Run from source

Requires Rust (`stable`, edition 2024). First build compiles Rune from its pinned git revision, so give it a few minutes.

```bash
# Clone
git clone https://github.com/PramaAditya/lesspass-native.git
cd lesspass-native

# Launch the desktop app
cargo run -p lesspass-native

# Run the MCP server on stdio
cargo run -p lesspass-mcp
```

Headless rendering is built into debug builds of the Rune app:

```bash
# Render a deterministic PNG of the filled state (no display server needed)
cargo run -p lesspass-native -- --snap assets/screenshot.png --scene filled --settle

# Dump the element/accessibility tree
cargo run -p lesspass-native -- --tree tree.json --scene filled --settle
```

Scenes: `default`, `filled`, `copied`, `error`.

## Package desktop apps

The repository includes [`rune.toml`](rune.toml) with bundle metadata (app name, bundle id `dev.prama.lesspassnative`, icon, category). With the Rune CLI:

```bash
cargo install --git https://github.com/anomalyco/rune --rev 6b841d5394d7a07c0e3fc25b37ca02dbd5ee43ec rune-cli

# From the repository root, on each target host:
rune bundle
```

`rune bundle` produces native packages on the host OS it runs on:

| Host | Outputs |
| :--- | :--- |
| Windows | portable app directory, `.zip`, `.msix` |
| Linux | FHS directory, `.tar.gz`, `.deb`, `.AppImage` |
| macOS | `.app`, `.app.zip`, `.dmg` |

Linux runtime needs `libxkbcommon0` and `libwayland-client0` (plus `libxkbcommon-x11-0` and `mesa-vulkan-drivers` on X11/software Vulkan setups). The MCP server is a separate binary: build it with `cargo build --release -p lesspass-mcp` and ship `lesspass-mcp` alongside the app.

## Connect an MCP client

Build the server and point any MCP stdio client at the binary:

```bash
cargo build --release -p lesspass-mcp
# binary: target/release/lesspass-mcp(.exe)
```

```json
{
  "mcpServers": {
    "lesspass": {
      "command": "/absolute/path/to/lesspass-mcp"
    }
  }
}
```

### Tools

| Tool | Arguments | Result |
| :--- | :--- | :--- |
| `generate_password` | `site` (string, required), `login` (string, required, may be empty), `master_password` (string, required), `length` (integer `6–35`, default `16`), `counter` (integer `>= 1`, default `1`), `lowercase` / `uppercase` / `digits` / `symbols` (booleans, default `true`) | Password text in `content[0].text`; validation failures return `isError: true` with a message. |
| `algorithm_info` | none | JSON description of the KDF, iteration count, salt format, character sets, and limits. |

Example `tools/call` payload:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "generate_password",
    "arguments": {
      "site": "example.org",
      "login": "contact@example.org",
      "master_password": "password"
    }
  }
}
```

Response text: `WHLpUL)e00[iHR+w`.

> **Security note for MCP use:** the `master_password` argument is sent by the MCP client to the local `lesspass-mcp` process over stdio. The server never logs, stores, or transmits it, but the client/agent orchestrating the call sees the argument. Use the desktop app directly when you do not want an agent in the loop.

## The algorithm in 30 seconds

Given `site`, `login`, `master_password`, `counter`, `length`, and the enabled character classes:

1. `salt = site + login + format!("{counter:x}")` (lowercase hex, no leading zeros).
2. `entropy = hex(PBKDF2-HMAC-SHA256(master_password, salt, 100_000, 32 bytes))`.
3. Interpret `entropy` as a big integer. Repeatedly divide by the combined character-set length, taking remainders as password characters until `length - rules` characters are produced.
4. From the remaining quotient, take one character per enabled class.
5. Insert those class characters pseudo-randomly into the generated string using the remaining quotient divisions.

Identical inputs always produce identical output, so changing `counter` is how you rotate a password for the same site/login. Verification vectors live in [`crates/lesspass-core/src/lib.rs`](crates/lesspass-core/src/lib.rs).

## Project layout

```text
lesspass-native/
├─ Cargo.toml                  # Workspace: pins Rune rev + required [patch.crates-io] entries
├─ rune.toml                   # `rune bundle` metadata (name, id, icon, category)
├─ assets/                     # Rust-orange key icon (SVG + PNGs), macOS tray template, screenshot
├─ crates/
│  ├─ lesspass-core/           # LessPass v2 algorithm + tests (reference vectors)
│  ├─ lesspass-mcp/            # MCP stdio server: lib.rs (protocol), main.rs, tests/protocol.rs
│  └─ lesspass-app/            # Rune desktop app (`lesspass-native` binary)
└─ .github/workflows/ci.yml    # Tests core+MCP; cargo check app on Windows/Linux/macOS
```

## Development

```bash
# Fast: algorithm + MCP protocol tests (no Rune compile)
cargo test -p lesspass-core -p lesspass-mcp

# Full: includes Rune headless UI tests
cargo test --workspace

# Compile-check the desktop app
cargo check -p lesspass-native
```

Rune is pinned to revision `6b841d5394d7a07c0e3fc25b37ca02dbd5ee43ec` on the `dev` branch. Cargo does not inherit `[patch.crates-io]` from a git dependency, so the `wgpu`, `wgpu-hal`, and `naga` patches in the root `Cargo.toml` must stay in lockstep with `crates/rune/Cargo.toml` at that revision. To bump Rune, update every `rev =` in the root manifest together and run `cargo check --workspace`.

## Credits & license

- Algorithm and compatibility target: [LessPass](https://github.com/lesspass/lesspass) by Guillaume Vincent, GPL-3.0.
- Original inline-field LessPass reimplementation: [Better LessPass](https://github.com/PramaAditya/better-lesspass) by Prama Aditya, GPL-3.0.
- Native UI framework: [Rune](https://github.com/anomalyco/rune) by Anomaly, MIT.
- Icon: recolored from Better LessPass to Rust orange (`#CE422B`).

LessPass Native is licensed under the **GNU General Public License v3.0 or later** — see [`LICENSE`](LICENSE).
