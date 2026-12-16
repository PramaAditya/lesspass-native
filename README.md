<p align="center">
  <img src="assets/icon-128.png" width="88" height="88" alt="LessPass Native icon: a white key on a Rust-orange rounded square">
</p>

<h1 align="center">LessPass Native</h1>

<p align="center">
  <b>Derive your LessPass v2 passwords in a native offline desktop app for Windows, Linux, and macOS — with a bundled MCP server for AI agents.</b>
  <br>
  No account, no cloud, no browser extension, no stored vault. Just your site, login, and master password.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/UI-Rune%20%28Rust%29-CE422B?style=flat-square" alt="Built with Rune">
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square" alt="Platforms: Windows, Linux, macOS">
  <img src="https://img.shields.io/badge/algorithm-LessPass%20v2-blueviolet?style=flat-square" alt="LessPass v2 compatible">
  <img src="https://img.shields.io/badge/MCP-stdio%20server-10b981?style=flat-square" alt="MCP stdio server included">
  <img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" alt="GPL-3.0 License">
</p>

<p align="center">
  <img src="assets/screenshot.png" width="430" alt="LessPass Native window showing a generated password for example.org">
</p>

<br>

---

## You know the master password. Do you remember the recipe?

You are on a fresh laptop, or a borrowed machine, or a machine where the browser extension is no longer installed. LessPass needs four things: the site, the login, your master password — and the exact settings you chose years ago. Was the length 14 or 16? Was the counter still 1? Did you turn symbols off?

One wrong toggle produces a different password, and because LessPass stores nothing, there is no reset email waiting to rescue you.

**LessPass Native turns that recipe into the same password every time, entirely on your machine.**

```mermaid
flowchart LR
    A["Site + Login + Master password + Options"] --> B["PBKDF2-HMAC-SHA256 (100,000 iterations)"]
    B --> C["Deterministic entropy division"]
    C --> D["Password + auto-clearing copy"]
```

- **Compatible by construction:** pure-Rust PBKDF2-HMAC-SHA256, the official LessPass v2 character sets, and reference vectors from `lesspass/lesspass` checked in the test suite.
- **Offline by design:** nothing in the app talks to the network — no telemetry, no update check, no sync, no saved profiles or master password. Copying uses Rune's secret clipboard write, which clears the password after 30 seconds if unchanged.
- **Native across desktops:** Windows taskbar icon, tray menu, and Win32 menu bar; macOS Dock icon, full menu bar, and menu-bar status item; Linux window icon, D-Bus global menu where available, and StatusNotifier tray.
- **Agent-ready when you want it:** the separate `lesspass-mcp` binary is a stateless stdio MCP server exposing `generate_password` and `algorithm_info`; the master password is passed explicitly per call.

<br>

---

## Try It in One Command (Zero Config)

No account, API key, telemetry, or network connection. You need Rust stable; the first build compiles Rune from its pinned git revision, so give it a few minutes.

```bash
# 1. Get the source
git clone https://github.com/PramaAditya/lesspass-native.git
cd lesspass-native

# 2. Open the desktop app (fill the fields, press Enter to generate)
cargo run -p lesspass-native

# 3. Or run the MCP server on stdin/stdout
cargo run -p lesspass-mcp
```

> Test vector built into the suite: `example.org` + `contact@example.org` + `password` with defaults (length 16, counter 1, all classes) produces `WHLpUL)e00[iHR+w`.

<br>

---

## Use With Your AI Agent (MCP)

The workspace includes `lesspass-mcp`, a stateless Model Context Protocol stdio server.

### 1. Build the server

```bash
# Builds target/release/lesspass-mcp(.exe)
cargo build --release -p lesspass-mcp
```

### 2. Point your MCP client at it

```json
{
  "mcpServers": {
    "lesspass": {
      "command": "/absolute/path/to/lesspass-mcp"
    }
  }
}
```

The client sees two tools:

| Tool | Inputs | Returns |
| :--- | :--- | :--- |
| `generate_password` | required: `site`, `login` (may be empty), `master_password`; optional: `length` 6–35 (16), `counter` ≥ 1 (1), `lowercase` / `uppercase` / `digits` / `symbols` (`true`) | Password text in `content[0].text`, or `isError: true` with a message. |
| `algorithm_info` | none | JSON summary of the KDF, iteration count, salt format, character sets, and limits. |

> **Security note:** `master_password` is sent by your MCP client to the local `lesspass-mcp` process over stdio. The server never logs or stores it, but the orchestrating agent sees the argument. Use the desktop app directly when you do not want an agent in the loop.

<br>

---

## Desktop Integration

LessPass Native behaves like a regular single-window app on every desktop, not a background daemon.

| Platform | Taskbar / Dock | Menu bar | Tray / status item |
| :--- | :--- | :--- | :--- |
| **Windows** | Taskbar button and Alt+Tab entry with the orange key icon, even from `cargo run` | Win32 menu bar: **Password**, **File** | Notification-area icon with *Show* / *Quit* |
| **macOS** | Regular Dock app with the app icon | Native App/Edit/Window menus plus **Password** | Menu-bar status item using the tinted key template |
| **Linux** | Window icon on X11 and Wayland | Global menu over D-Bus where supported | StatusNotifier tray icon |

Menus and shortcuts:

- **Password › Generate Password** — `Ctrl+Enter` (`⌘↩` on macOS)
- **Password › Copy Password** — `Shift+Ctrl+C` (`⇧⌘C` on macOS)
- **File › Quit LessPass Native** — `Ctrl+Q` on Windows/Linux; macOS uses the standard app-menu Quit (`⌘Q`)

> Clicking the tray/status icon opens or focuses the window; its menu offers *Show* and *Quit*. Closing the window quits the app. On Linux without a StatusNotifier host the tray logs a warning and the app keeps running. Headless runs (`--snap`, `--script`, etc.) skip the tray entirely.

<br>

---

## Package Native Apps

[`rune.toml`](rune.toml) carries the bundle metadata (name, id `dev.prama.lesspassnative`, icon, category). Install the Rune CLI at the same pinned revision and run it on each target host:

```bash
# Install the matching Rune CLI
cargo install --git https://github.com/anomalyco/rune --rev 5ceff9cc8bf3e7cce1610986cfce0f14e1dee549 rune-cli

# From the repository root, on Windows, Linux, or macOS
rune bundle
```

| Host | Available formats |
| :--- | :--- |
| **Windows** | Portable app directory, `.zip`, setup `.exe`, `.msix` |
| **Linux** | FHS directory, `.tar.gz`, `.deb`, `.AppImage` |
| **macOS** | `.app`, `.app.zip`, `.dmg` |

> Linux runtime needs `libxkbcommon0` and `libwayland-client0` (plus `libxkbcommon-x11-0` and `mesa-vulkan-drivers` on X11 or software Vulkan setups). The MCP server is a separate binary: ship `lesspass-mcp` alongside the app.

### Automatic releases

Pushing a semver tag such as `v0.1.0` runs [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds and attaches these assets to the GitHub Release:

- **Windows** — portable `.zip` and self-extracting `-setup.exe` (per-user install under `%LOCALAPPDATA%\Programs\LessPass Native`, Start menu shortcut, Apps & features entry, `--uninstall`, and `--quiet --no-launch`)
- **Linux** — `.tar.gz` and `.deb`
- **macOS (Apple Silicon)** — `.app.zip` and `.dmg` (ad-hoc signed by default; use `--sign-identity` locally for a Developer ID build)

Each platform also ships its `lesspass-mcp-<platform>` stdio server binary in the same release.

<br>

---

## How It Derives the Password

Given `site`, `login`, `master_password`, `counter`, `length`, and the enabled character classes:

1. `salt = site + login + lowercase_hex(counter)` — no leading zeros.
2. `entropy = hex(PBKDF2-HMAC-SHA256(master_password, salt, 100_000, 32 bytes))`.
3. Interpret `entropy` as a big integer; repeatedly divide by the combined character-set size, taking remainders as characters until `length - classes` characters exist.
4. Take one character per enabled class from the remaining quotient and insert those characters pseudo-randomly into the result.

Identical inputs always produce identical output, so incrementing **Counter** is how you rotate a password for the same site and login. Reference vectors and edge-case tests live in [`crates/lesspass-core/src/lib.rs`](crates/lesspass-core/src/lib.rs).

<br>

---

## Reference & Development

| Command | Purpose |
| :--- | :--- |
| `cargo run -p lesspass-native` | Launch the desktop app |
| `cargo run -p lesspass-mcp` | Run the MCP stdio server |
| `cargo test -p lesspass-core -p lesspass-mcp` | Algorithm + protocol tests without compiling Rune |
| `cargo test --workspace` | Everything, including headless Rune UI tests |
| `cargo run -p lesspass-native -- --snap shot.png --scene filled --settle` | Render a deterministic PNG without a window |
| `cargo run -p lesspass-native -- --tree tree.json --scene filled --settle` | Dump the element and accessibility tree |

Snapshot scenes: `default`, `filled`, `copied`, `error`. Headless rendering is provided by Rune's tooling feature, which is enabled in this crate.

Rune is pinned to revision `5ceff9cc8bf3e7cce1610986cfce0f14e1dee549` on the `dev` branch. Cargo does not inherit `[patch.crates-io]` from a git dependency, so the `wgpu`, `wgpu-hal`, and `naga` patches in the root `Cargo.toml` must stay in lockstep with `crates/rune/Cargo.toml` at that revision. To bump Rune, update every `rev =` in the root manifest together, adjust the feature list in [`crates/lesspass-app/Cargo.toml`](crates/lesspass-app/Cargo.toml), and run `cargo check --workspace`.

CI runs the core and MCP tests on Ubuntu and `cargo check -p lesspass-native` on Ubuntu, Windows, and macOS.

<br>

---

## Credits & License

- Algorithm and compatibility target: [LessPass](https://github.com/lesspass/lesspass) by Guillaume Vincent, GPL-3.0.
- Original inline-field LessPass reimplementation: [Better LessPass](https://github.com/PramaAditya/better-lesspass) by Prama Aditya, GPL-3.0.
- Native UI framework: [Rune](https://github.com/anomalyco/rune) by Anomaly, MIT.
- Icon: the Better LessPass key, recolored to Rust orange (`#CE422B`).

<p align="center">
  <a href="https://github.com/PramaAditya/lesspass-native">Source</a> · <a href="https://github.com/PramaAditya/lesspass-native/issues">Issues</a> · <a href="https://github.com/lesspass/lesspass">LessPass upstream</a>
</p>

<p align="center">
  <sub>GNU General Public License v3.0 or later — see <a href="LICENSE">LICENSE</a>.</sub>
</p>
