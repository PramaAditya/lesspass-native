//! LessPass Native — a standalone, offline LessPass v2 desktop app rendered with Rune.
//!
//! Run the window with `cargo run -p lesspass-native`, or render a headless snapshot with
//! `cargo run -p lesspass-native -- --snap shot.png --scene filled --settle`.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lesspass_core::{DEFAULT_COUNTER, DEFAULT_LENGTH, MAX_LENGTH, MIN_LENGTH, Profile};
use rune::tok::{self, Theme, motion, radius, type_};
use rune::{
    App, AppHandle, AppSpec, Color, Cx, El, MenuItem, Shortcut, TextEdit, TextStyle, Tray,
    TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, WindowHandle, col, el, row, text,
    text_input,
};

const APP_ID: &str = "dev.prama.lesspassnative";
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON_16_PNG: &[u8] = include_bytes!("../../../assets/icon-16.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON_32_PNG: &[u8] = include_bytes!("../../../assets/icon-32.png");
#[cfg(target_os = "macos")]
const MAC_TRAY_TEMPLATE_PNG: &[u8] = include_bytes!("../../../assets/tray-template.png");

const RUST_ORANGE: u32 = 0xCE_422B;
const RUST_ORANGE_HOVER: u32 = 0xDD_58_3E;
const RUST_ORANGE_PRESS: u32 = 0xB7_35_20;
const COPY_CLEAR_AFTER: Duration = Duration::from_secs(30);
const COPIED_BADGE_FOR: Duration = Duration::from_secs(2);
const MAX_COUNTER: u32 = 999_999;

fn rust_orange() -> Color {
    Color::srgb(RUST_ORANGE)
}

fn rust_orange_hover() -> Color {
    Color::srgb(RUST_ORANGE_HOVER)
}

fn rust_orange_press() -> Color {
    Color::srgb(RUST_ORANGE_PRESS)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Lowercase,
    Uppercase,
    Digits,
    Symbols,
}

impl Class {
    fn key(self) -> &'static str {
        match self {
            Class::Lowercase => "lowercase",
            Class::Uppercase => "uppercase",
            Class::Digits => "digits",
            Class::Symbols => "symbols",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Class::Lowercase => "Lowercase",
            Class::Uppercase => "Uppercase",
            Class::Digits => "Digits",
            Class::Symbols => "Symbols",
        }
    }

    fn sample(self) -> &'static str {
        match self {
            Class::Lowercase => "a-z",
            Class::Uppercase => "A-Z",
            Class::Digits => "0-9",
            Class::Symbols => "!@#$",
        }
    }
}

struct State {
    site: TextEdit,
    login: TextEdit,
    master: TextEdit,
    reveal_master: bool,
    length: u8,
    counter: u32,
    lowercase: bool,
    uppercase: bool,
    digits: bool,
    symbols: bool,
    result: Option<String>,
    error: Option<String>,
    copied: bool,
    copied_at: Option<Instant>,
    tray: Option<Tray>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            site: TextEdit::default(),
            login: TextEdit::default(),
            master: TextEdit::default().secure(),
            reveal_master: false,
            length: DEFAULT_LENGTH,
            counter: DEFAULT_COUNTER,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            result: None,
            error: None,
            copied: false,
            copied_at: None,
            tray: None,
        }
    }
}

impl State {
    fn profile(&self) -> Profile {
        Profile {
            site: self.site.text.trim().to_string(),
            login: self.login.text.trim().to_string(),
            length: self.length,
            counter: self.counter,
            lowercase: self.lowercase,
            uppercase: self.uppercase,
            digits: self.digits,
            symbols: self.symbols,
        }
    }

    fn clear_output(&mut self) {
        self.result = None;
        self.error = None;
        self.copied = false;
        self.copied_at = None;
    }

    fn generate(&mut self) {
        self.result = None;
        self.error = None;
        self.copied = false;
        self.copied_at = None;

        if self.site.text.trim().is_empty() {
            self.error = Some("Enter a site, for example example.org.".to_string());
            return;
        }
        if self.master.text.is_empty() {
            self.error = Some("Enter your master password.".to_string());
            return;
        }

        match lesspass_core::generate(&self.profile(), &self.master.text) {
            Ok(password) => self.result = Some(password),
            Err(err) => self.error = Some(err.to_string()),
        }
    }

    fn class_enabled(&self, class: Class) -> bool {
        match class {
            Class::Lowercase => self.lowercase,
            Class::Uppercase => self.uppercase,
            Class::Digits => self.digits,
            Class::Symbols => self.symbols,
        }
    }

    fn set_class(&mut self, class: Class, on: bool) {
        match class {
            Class::Lowercase => self.lowercase = on,
            Class::Uppercase => self.uppercase = on,
            Class::Digits => self.digits = on,
            Class::Symbols => self.symbols = on,
        }
    }

    fn toggle_class(&mut self, class: Class) {
        let enabled = self.class_enabled(class);
        let enabled_count = [self.lowercase, self.uppercase, self.digits, self.symbols]
            .into_iter()
            .filter(|on| *on)
            .count();
        self.clear_output();
        if enabled && enabled_count <= 1 {
            self.error = Some("Keep at least one character class enabled.".to_string());
            return;
        }
        self.set_class(class, !enabled);
    }

    fn step_length(&mut self, delta: i16) {
        let next = (i16::from(self.length) + delta).clamp(i16::from(MIN_LENGTH), i16::from(MAX_LENGTH));
        if next as u8 != self.length {
            self.length = next as u8;
            self.clear_output();
        }
    }

    fn step_counter(&mut self, delta: i64) {
        let next = (i64::from(self.counter) + delta).clamp(1, i64::from(MAX_COUNTER));
        if next as u32 != self.counter {
            self.counter = next as u32;
            self.clear_output();
        }
    }

    fn toggle_reveal(&mut self) {
        self.reveal_master = !self.reveal_master;
    }
}

fn copy_password(s: &mut State, tx: &mut Tx) {
    let Some(password) = s.result.clone() else {
        return;
    };
    let _copy = tx.copy_secret(password, COPY_CLEAR_AFTER);
    s.copied = true;
    s.copied_at = Some(Instant::now());
    tx.wake_after(COPIED_BADGE_FOR);
}

fn poll(s: &mut State, _t: f64, _tx: &mut Tx) -> bool {
    if let Some(since) = s.copied_at {
        if since.elapsed() >= COPIED_BADGE_FOR {
            s.copied_at = None;
            s.copied = false;
            return true;
        }
    }
    false
}

fn input_el(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    edit: &TextEdit,
    t: Theme,
    input_bg: Color,
    accent: Color,
    secure: bool,
    revealed: bool,
) -> El {
    let mut input = text_input(edit, TextStyle::new(14.0, 400.0))
        .key(key)
        .label(label)
        .single_line()
        .h(38.0)
        .px(12.0)
        .color(t.text)
        .fill(input_bg)
        .radius(radius::MD)
        .border(1.0, t.card_border)
        .placeholder(placeholder, t.text_secondary.alpha(0.65))
        .caret(accent, accent.alpha(0.25));
    if secure {
        input = input.secure().revealed(revealed);
    }
    input
}

fn step_button<F>(
    key: &'static str,
    glyph: &'static str,
    label: &'static str,
    t: Theme,
    enabled: bool,
    on_press: F,
) -> El
where
    F: Fn(&mut State) + 'static,
{
    el().key(key)
        .role("button")
        .label(label)
        .focusable(enabled)
        .size(30.0, 30.0)
        .center()
        .radius(radius::SM)
        .fill(t.control_off)
        .hover(if enabled { t.hover } else { Color::TRANSPARENT })
        .press(if enabled { t.press } else { Color::TRANSPARENT })
        .disabled(!enabled)
        .on_press(on_press)
        .child(
            text(glyph)
                .font(TextStyle::new(16.0, 600.0))
                .color(if enabled { t.text } else { t.text_secondary.alpha(0.45) }),
        )
}

fn toggle_chip(class: Class, on: bool, t: Theme, accent: Color) -> El {
    let (w, h, k) = (30.0, 16.0, 12.0);
    let inset = (h - k) / 2.0;
    let switch = el()
        .key("switch")
        .size(w, h)
        .radius(h / 2.0)
        .fill(if on { accent } else { t.control_off })
        .motion(motion::SNAPPY)
        .child(
            el().key("knob")
                .size(k, k)
                .radius(k / 2.0)
                .absolute(if on { w - k - inset } else { inset }, inset)
                .fill(t.knob),
        );

    el().key(format!("class-{}", class.key()))
        .role("switch")
        .label(class.label())
        .checked(on)
        .focusable(true)
        .grow(1.0)
        .h(34.0)
        .px(10.0)
        .center_y()
        .justify_between()
        .radius(radius::MD)
        .fill(t.control_track)
        .border(1.0, if on { accent.alpha(0.45) } else { t.card_border })
        .hover(t.hover)
        .press(t.press)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.toggle_class(class))
        .child(
            col()
                .gap(1.0)
                .child(
                    text(class.label())
                        .font(type_::LABEL)
                        .color(if on { t.text } else { t.text_secondary }),
                )
                .child(
                    text(class.sample())
                        .font(TextStyle::new(10.5, 500.0).mono())
                        .color(t.text_secondary),
                ),
        )
        .child(switch)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let accent = rust_orange();
    let input_bg = if dark { t.control_track } else { Color::WHITE };

    let header = row()
        .key("header")
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            el().key("brand-mark")
                .size(38.0, 38.0)
                .radius(10.0)
                .center()
                .fill(accent)
                .child(
                    text("LP")
                        .font(TextStyle::new(14.0, 700.0).mono())
                        .color(Color::WHITE),
                ),
        )
        .child(
            col()
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .child(
                    text("LessPass Native")
                        .font(TextStyle::new(19.0, 700.0))
                        .color(t.text),
                )
                .child(
                    text("Deterministic passwords, computed offline.")
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        );

    let site_input = input_el(
        "site",
        "Site",
        "example.org",
        &s.site,
        t,
        input_bg,
        accent,
        false,
        false,
    )
    .w_full()
    .on_edit(|s: &mut State| &mut s.site)
    .on_input_change(|s: &mut State, _| s.clear_output())
    .on_submit(|s: &mut State, _| s.generate());

    let login_input = input_el(
        "login",
        "Login",
        "you@example.org (optional)",
        &s.login,
        t,
        input_bg,
        accent,
        false,
        false,
    )
    .w_full()
    .on_edit(|s: &mut State| &mut s.login)
    .on_input_change(|s: &mut State, _| s.clear_output())
    .on_submit(|s: &mut State, _| s.generate());

    let master_input = input_el(
        "master",
        "Master password",
        "Your LessPass master password",
        &s.master,
        t,
        input_bg,
        accent,
        true,
        s.reveal_master,
    )
    .grow(1.0)
    .on_edit(|s: &mut State| &mut s.master)
    .on_input_change(|s: &mut State, _| s.clear_output())
    .on_submit(|s: &mut State, _| s.generate());

    let reveal_button = el()
        .key("toggle-master")
        .role("button")
        .label(if s.reveal_master {
            "Hide master password"
        } else {
            "Show master password"
        })
        .focusable(true)
        .h(38.0)
        .px(12.0)
        .center()
        .radius(radius::MD)
        .fill(t.control_track)
        .border(1.0, t.card_border)
        .hover(t.hover)
        .press(t.press)
        .on_press(|s: &mut State| s.toggle_reveal())
        .child(
            text(if s.reveal_master { "Hide" } else { "Show" })
                .font(type_::LABEL)
                .color(t.text_secondary),
        );

    let account_card = col()
        .key("account-card")
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            col()
                .key("site-field")
                .w_full()
                .gap(4.0)
                .child(text("Site").font(type_::LABEL).color(t.text_secondary))
                .child(site_input),
        )
        .child(
            col()
                .key("login-field")
                .w_full()
                .gap(4.0)
                .child(text("Login").font(type_::LABEL).color(t.text_secondary))
                .child(login_input),
        )
        .child(
            col()
                .key("master-field")
                .w_full()
                .gap(4.0)
                .child(
                    text("Master password")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .key("master-row")
                        .w_full()
                        .gap(6.0)
                        .child(master_input)
                        .child(reveal_button),
                ),
        );

    let length_row = row()
        .key("length-row")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Length").font(type_::BODY).color(t.text))
        .child(
            row()
                .key("length-stepper")
                .gap(6.0)
                .center_y()
                .child(step_button(
                    "length-dec",
                    "−",
                    "Decrease length",
                    t,
                    s.length > MIN_LENGTH,
                    |s: &mut State| s.step_length(-1),
                ))
                .child(
                    el().key("length-value")
                        .w(34.0)
                        .center()
                        .child(
                            text(format!("{}", s.length))
                                .font(TextStyle::new(14.0, 600.0).mono())
                                .color(t.text),
                        ),
                )
                .child(step_button(
                    "length-inc",
                    "+",
                    "Increase length",
                    t,
                    s.length < MAX_LENGTH,
                    |s: &mut State| s.step_length(1),
                )),
        );

    let counter_row = row()
        .key("counter-row")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Counter").font(type_::BODY).color(t.text))
        .child(
            row()
                .key("counter-stepper")
                .gap(6.0)
                .center_y()
                .child(step_button(
                    "counter-dec",
                    "−",
                    "Decrease counter",
                    t,
                    s.counter > 1,
                    |s: &mut State| s.step_counter(-1),
                ))
                .child(
                    el().key("counter-value")
                        .w(52.0)
                        .center()
                        .child(
                            text(format!("{}", s.counter))
                                .font(TextStyle::new(14.0, 600.0).mono())
                                .color(t.text),
                        ),
                )
                .child(step_button(
                    "counter-inc",
                    "+",
                    "Increase counter",
                    t,
                    s.counter < MAX_COUNTER,
                    |s: &mut State| s.step_counter(1),
                )),
        );

    let options_card = col()
        .key("options-card")
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(length_row)
        .child(counter_row)
        .child(
            el().key("options-divider")
                .w_full()
                .h(1.0)
                .fill(t.separator),
        )
        .child(
            row()
                .key("classes-row-1")
                .w_full()
                .gap(8.0)
                .child(toggle_chip(Class::Lowercase, s.lowercase, t, accent))
                .child(toggle_chip(Class::Uppercase, s.uppercase, t, accent)),
        )
        .child(
            row()
                .key("classes-row-2")
                .w_full()
                .gap(8.0)
                .child(toggle_chip(Class::Digits, s.digits, t, accent))
                .child(toggle_chip(Class::Symbols, s.symbols, t, accent)),
        );

    let generate_button = el()
        .key("generate")
        .role("button")
        .label("Generate password")
        .default_button()
        .focusable(true)
        .w_full()
        .h(42.0)
        .center()
        .radius(10.0)
        .fill(accent)
        .hover(rust_orange_hover())
        .press(rust_orange_press())
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.generate())
        .child(
            text("Generate Password")
                .font(TextStyle::new(14.0, 600.0))
                .color(Color::WHITE),
        );

    let mut content = col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(10.0)
        .fill(t.bg)
        .child(header)
        .child(account_card)
        .child(options_card)
        .child(generate_button);

    if let Some(error) = &s.error {
        content = content.child(
            row()
                .key("error")
                .w_full()
                .padding(10.0)
                .radius(radius::MD)
                .fill(accent.alpha(0.14))
                .border(1.0, accent.alpha(0.4))
                .child(
                    text(error.clone())
                        .font(type_::LABEL)
                        .color(t.text)
                        .wrap(),
                ),
        );
    }

    if let Some(password) = &s.result {
        let copy = el()
            .key("copy")
            .role("button")
            .label("Copy password")
            .focusable(true)
            .h(32.0)
            .px(14.0)
            .center()
            .radius(radius::MD)
            .fill(if s.copied { t.control_off } else { accent })
            .hover(if s.copied {
                Color::TRANSPARENT
            } else {
                rust_orange_hover()
            })
            .press(if s.copied {
                Color::TRANSPARENT
            } else {
                rust_orange_press()
            })
            .motion(motion::SNAPPY)
            .on_press(copy_password)
            .child(
                text(if s.copied { "Copied" } else { "Copy" })
                    .font(type_::LABEL)
                    .color(if s.copied {
                        t.text_secondary
                    } else {
                        Color::WHITE
                    }),
            );

        content = content.child(
            col()
                .key("result")
                .w_full()
                .gap(8.0)
                .padding(12.0)
                .radius(radius::LG)
                .fill(t.card)
                .border(1.0, accent.alpha(0.4))
                .child(
                    row()
                        .key("result-header")
                        .w_full()
                        .justify_between()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text("Generated password")
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        )
                        .child(copy),
                )
                .child(
                    text(password.clone())
                        .key("result-password")
                        .font(TextStyle::new(19.0, 600.0).mono())
                        .color(t.text)
                        .selectable(true)
                        .wrap(),
                )
                .child(
                    text(if s.copied {
                        "Copied to clipboard. It clears automatically after 30 seconds."
                    } else {
                        "Nothing is stored. Derived from your inputs on this device."
                    })
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .truncate(),
                ),
        );
    }

    // Keep the footer at the bottom even before a password exists.
    content = content.child(el().key("flex-spacer").grow(1.0).min_h(0.0)).child(
        col()
            .key("footer")
            .w_full()
            .gap(2.0)
            .child(
                text("LessPass v2 · PBKDF2-SHA256 · 100,000 iterations · 100% offline")
                    .font(TextStyle::new(11.0, 500.0))
                    .color(t.text_secondary)
                    .truncate(),
            )
            .child(
                text("MCP server included: run `lesspass-mcp` for agent access")
                    .font(TextStyle::new(11.0, 500.0))
                    .color(t.text_secondary.alpha(0.75))
                    .truncate(),
            ),
    );

    content
}

fn scene_filled(s: &mut State) {
    s.site = TextEdit::new("example.org");
    s.login = TextEdit::new("contact@example.org");
    s.master = TextEdit::new("password").secure();
    s.generate();
}

fn scene_copied(s: &mut State) {
    scene_filled(s);
    s.copied = true;
    s.copied_at = Some(Instant::now());
}

fn scene_error(s: &mut State) {
    s.site = TextEdit::new("");
    s.generate();
}

fn shortcut(spec: &str) -> Shortcut {
    spec.parse().expect("menu shortcut must parse")
}

/// Native application menu bar items. On macOS they extend the process menu bar (Rune keeps
/// the standard App/Edit/Window items); on Windows they attach a Win32 menu bar to the window;
/// on Linux they export through the desktop's global menu host when one is running.
fn password_menu_items() -> Vec<MenuItem<State>> {
    vec![
        MenuItem::new("Generate Password", |s: &mut State, _: &mut Tx| s.generate())
            .id("password-generate")
            .menu("Password")
            .key_equivalent(shortcut("mod+enter")),
        MenuItem::new("Copy Password", |s: &mut State, tx: &mut Tx| copy_password(s, tx))
            .id("password-copy")
            .menu("Password")
            .key_equivalent(shortcut("shift+mod+c")),
    ]
}

/// Windows and Linux do not have a default macOS-style app menu with Quit, so give the Win32
/// menu bar a File › Quit item (macOS keeps the standard Quit in the application menu).
#[cfg(not(target_os = "macos"))]
fn file_menu_items() -> Vec<MenuItem<State>> {
    vec![
        MenuItem::new("Quit LessPass Native", |_: &mut State, tx: &mut Tx| tx.quit())
            .id("file-quit")
            .menu("File")
            .key_equivalent(shortcut("mod+q")),
    ]
}

/// System tray / menu bar extra icon: template key on macOS (tinted by the menu bar), orange
/// key at 16px and 32px on Windows/Linux.
fn tray_icon() -> Result<TrayIcon, TrayError> {
    #[cfg(target_os = "macos")]
    {
        let one = TrayIcon::from_png_resized(MAC_TRAY_TEMPLATE_PNG, 22)?;
        let two = TrayIcon::from_png_resized(MAC_TRAY_TEMPLATE_PNG, 44)?;
        Ok(one.with_representation(two).template(true))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let big = TrayIcon::from_png_resized(TRAY_ICON_32_PNG, 32)?;
        let small = TrayIcon::from_png_resized(TRAY_ICON_16_PNG, 16)?;
        Ok(big.with_representation(small))
    }
}

fn tray_menu_items() -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", "Show LessPass Native"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit LessPass Native"),
    ]
}

fn install_tray(handle: AppHandle<State>) {
    let icon = match tray_icon() {
        Ok(icon) => icon,
        Err(err) => {
            eprintln!("lesspass-native: system tray icon unavailable: {err}");
            return;
        }
    };
    let spec = TraySpec::new(APP_ID, "LessPass Native", icon)
        .tooltip("LessPass Native — deterministic passwords, offline")
        .menu(tray_menu_items());

    let event_handle = handle.clone();
    match Tray::new(spec, move |event: TrayEvent| match event {
        TrayEvent::Activate { token } => {
            if let Some(token) = token {
                event_handle.activate(token);
            } else {
                event_handle.open();
            }
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => event_handle.open(),
            "quit" => event_handle.quit(),
            _ => {}
        },
        _ => {}
    }) {
        // Dropping a Tray removes its icon, so the app state owns the handle for its lifetime.
        Ok(tray) => handle.update(move |s: &mut State, _: &mut Tx| s.tray = Some(tray)),
        Err(err) => eprintln!("lesspass-native: system tray unavailable: {err}"),
    }
}

/// Windows installer specification for the `RNWINSETUP_V1` setup executable: installs per-user to
/// `%LOCALAPPDATA%\Programs\LessPass Native`, creates the Start menu shortcut, registers
/// Apps & features, and handles `--uninstall`.
#[cfg(target_os = "windows")]
fn windows_installer_spec() -> rune_update::win_install::ProductSpec {
    rune_update::win_install::ProductSpec::new(
        "LessPass Native",
        APP_ID,
        "lesspass-native.exe",
        env!("CARGO_PKG_VERSION"),
    )
    .with_folder("LessPass Native")
    .with_shortcut_basename("LessPass Native")
    .with_publisher("Prama Aditya Putra")
    .with_homepage("https://github.com/PramaAditya/lesspass-native")
    .with_scheme("")
}

fn main() {
    // Must run before window/icon initialization: handles setup.exe overlay installation,
    // `--install-windows`, and `--uninstall` and returns immediately on a normal launch.
    #[cfg(target_os = "windows")]
    rune_update::win_install::run_if_asked_with_product(
        || Some(windows_installer_spec()),
        || None,
    );

    // Windows taskbar/Alt+Tab and the macOS Dock use this icon even when running unbundled
    // from Cargo; packaged builds also embed the same artwork via rune.toml.
    if let Err(err) = rune::set_app_icon(APP_ICON_PNG) {
        eprintln!("lesspass-native: app icon unavailable: {err}");
    }

    let headless = rune::is_headless();
    let spec = AppSpec::<State> {
        scenes: &[
            ("default", |_| {}),
            ("filled", scene_filled),
            ("copied", scene_copied),
            ("error", scene_error),
        ],
        min_size: Some((400.0, 640.0)),
        poll: Some(poll),
        ..AppSpec::new("LessPass Native", (460.0, 720.0), State::default, view)
    };

    let mut app = App::new(spec);
    #[cfg(target_os = "windows")]
    {
        // Rune's wgpu DX12 path at the pinned revision can hit a device-lost validation error on
        // some Windows GPUs (`set_bind_group called before set_pipeline`), leaving headless snapshots
        // blank and logging GPU errors. This form only uses CPU-renderable primitives, so stay on
        // CpuPainter on Windows for a clean window and reliable snapshots.
        app = app.cpu_first(rune::CpuFirst::Only);
    }
    for item in password_menu_items() {
        app = app.menu_item(item);
    }
    #[cfg(not(target_os = "macos"))]
    for item in file_menu_items() {
        app = app.menu_item(item);
    }

    let ready_handle = app.handle();
    let tray_installed = Arc::new(AtomicBool::new(false));
    app = app.on_ready(move |_: &WindowHandle| {
        if headless || tray_installed.swap(true, Ordering::AcqRel) {
            return;
        }
        install_tray(ready_handle.clone());
    });

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn headless() -> Runtime<State> {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        Runtime::new(State::default(), view, (460.0, 720.0), env)
    }

    #[test]
    fn embedded_app_and_tray_icons_decode() {
        tray_icon().expect("platform tray icon decodes");
        TrayIcon::from_png_resized(include_bytes!("../../../assets/tray-template.png"), 22)
            .expect("macOS tray template decodes");
        TrayIcon::from_png_resized(APP_ICON_PNG, 256).expect("app icon decodes");
    }

    #[test]
    fn generate_button_derives_reference_password_and_copy_requests_clipboard() {
        let mut rt = headless();
        rt.frame(0.0);

        rt.update(|s, _| {
            s.site = TextEdit::new("example.org");
            s.login = TextEdit::new("contact@example.org");
            s.master = TextEdit::new("password").secure();
        });
        rt.frame(1.0 / 60.0);

        let (x, y) = rt.find("generate").expect("generate button is laid out");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }

        assert_eq!(rt.state.result.as_deref(), Some("WHLpUL)e00[iHR+w"));
        assert!(rt.state.error.is_none());
        assert!(rt.find("result-password").is_some());

        let (x, y) = rt.find("copy").expect("copy button is laid out");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);

        assert!(rt.state.copied);
        let write = rt.take_copy_request().expect("copy queues a clipboard write");
        assert_eq!(write.content().text(), "WHLpUL)e00[iHR+w");
    }

    #[test]
    fn editing_inputs_clears_a_stale_password() {
        let mut rt = headless();
        rt.frame(0.0);
        rt.update(|s, _| {
            s.site = TextEdit::new("example.org");
            s.login = TextEdit::new("contact@example.org");
            s.master = TextEdit::new("password").secure();
            s.generate();
        });
        assert!(rt.state.result.is_some());

        rt.update(|s, _| s.master = TextEdit::new("password!").secure());
        rt.frame(1.0 / 60.0);
        rt.update(|s, _| s.clear_output());
        rt.frame(1.0 / 60.0);
        assert!(rt.state.result.is_none());
    }

    #[test]
    fn missing_site_surfaces_an_error_instead_of_a_password() {
        let mut rt = headless();
        rt.frame(0.0);
        rt.update(|s, _| {
            s.master = TextEdit::new("password").secure();
            s.generate();
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.result.is_none());
        assert!(rt.state.error.as_deref().unwrap().contains("site"));
        assert!(rt.find("error").is_some());
    }

    #[test]
    fn last_enabled_character_class_cannot_be_turned_off() {
        let mut rt = headless();
        rt.frame(0.0);
        rt.update(|s, _| {
            s.lowercase = false;
            s.uppercase = false;
            s.digits = false;
            s.symbols = true;
            s.toggle_class(Class::Symbols);
        });
        assert!(rt.state.symbols);
        assert!(rt.state.error.is_some());
    }

    #[test]
    fn steppers_clamp_to_lesspass_limits() {
        let mut rt = headless();
        rt.frame(0.0);
        rt.update(|s, _| {
            for _ in 0..100 {
                s.step_length(-1);
                s.step_counter(-1);
            }
        });
        assert_eq!(rt.state.length, MIN_LENGTH);
        assert_eq!(rt.state.counter, 1);

        rt.update(|s, _| {
            for _ in 0..100 {
                s.step_length(1);
                s.step_counter(1);
            }
        });
        assert_eq!(rt.state.length, MAX_LENGTH);
        assert_eq!(rt.state.counter, 101);
    }
}
