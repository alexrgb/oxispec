//! `oxispec web theme init` and `oxispec web theme check`.
//!
//! The list of tokens and the shipped themes come from `design/tokens.json`, which the build of
//! the app writes into the binary, so a theme is made and checked against the list the app is
//! made from. Nothing here is copied from the app by hand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use oxispec_core::config;
use serde_json::{Value, json};

use crate::webhost;

/// Where the themes of a project are when the config does not say.
const DEFAULT_DIR: &str = "design/themes";

struct Token {
    name: String,
    semantic: bool,
    value: String,
    purpose: String,
}

struct Shipped {
    values: BTreeMap<String, String>,
}

struct Design {
    tokens: Vec<Token>,
    themes: BTreeMap<String, Shipped>,
}

impl Design {
    fn load() -> Result<Design> {
        let bytes = webhost::embedded_file("design/tokens.json")
            .ok_or_else(|| anyhow!("this build has no list of the design system"))?;
        let list: Value = serde_json::from_slice(bytes)?;
        let text = |v: &Value, key: &str| v[key].as_str().unwrap_or("").to_string();
        let tokens = list["tokens"]
            .as_array()
            .context("the list of tokens is not a list")?
            .iter()
            .map(|t| Token {
                name: text(t, "name"),
                semantic: t["layer"] == "semantic",
                value: text(t, "value"),
                purpose: text(t, "purpose"),
            })
            .collect();
        let mut themes = BTreeMap::new();
        for (name, theme) in list["themes"]
            .as_object()
            .context("no themes in the list")?
        {
            let values = theme["values"]
                .as_object()
                .context("a theme without values")?
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                .collect();
            themes.insert(name.clone(), Shipped { values });
        }
        Ok(Design { tokens, themes })
    }

    fn token(&self, name: &str) -> Option<&Token> {
        self.tokens.iter().find(|t| t.name == name)
    }
}

/// The folder of the themes of the project.
fn themes_dir(root: &Path, cfg: &config::Config) -> PathBuf {
    root.join(cfg.web.themes.as_deref().unwrap_or(DEFAULT_DIR))
}

// spec: REQ-WEB-0022
/// Makes a theme: its folder, `theme.json`, and `theme.css` with every token listed.
// spec: REQ-WEB-0025
pub fn init(root: &Path, name: &str, mode: &str, from: Option<&str>, package: bool) -> Result<()> {
    let cfg = config::load(root)?;
    if !webhost::is_theme_id(name) {
        bail!("`{name}` is not a name for a theme: use letters, digits, `-` and `_`");
    }
    let design = Design::load()?;
    let base = from.unwrap_or(mode);
    let Some(shipped) = design.themes.get(base) else {
        let names: Vec<&str> = design.themes.keys().map(String::as_str).collect();
        bail!(
            "there is no shipped theme `{base}` to start from; the shipped ones are {}",
            names.join(" and ")
        );
    };
    let dir = themes_dir(root, &cfg).join(name);
    if dir.exists() {
        bail!(
            "{} already exists; choose another name, or edit it",
            dir.display()
        );
    }
    let mut css = format!(
        "/* The theme `{name}`. Every token of the design system is listed here with what it is for.\n   \
         The semantic tokens are set to the values of the shipped `{base}` theme: change them.\n   \
         The basic tokens are commented out with their defaults: uncomment one to change it.\n   \
         `oxispec web theme check` says what is wrong. */\n:root[data-theme=\"{name}\"] {{\n"
    );
    for token in design.tokens.iter().filter(|t| t.semantic) {
        let value = shipped.values.get(&token.name).unwrap_or(&token.value);
        css.push_str(&format!(
            "  /* {} */\n  {}: {value};\n",
            token.purpose, token.name
        ));
    }
    css.push('\n');
    for token in design.tokens.iter().filter(|t| !t.semantic) {
        css.push_str(&format!(
            "  /* {} */\n  /* {}: {}; */\n",
            token.purpose, token.name, token.value
        ));
    }
    css.push_str("}\n");
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let info = serde_json::to_string_pretty(&json!({"name": name, "mode": mode}))?;
    std::fs::write(dir.join("theme.json"), format!("{info}\n"))?;
    std::fs::write(dir.join("theme.css"), css)?;
    if package {
        // The design package has the version of oxispec, so the theme asks for this one.
        let manifest = serde_json::to_string_pretty(&json!({
            "name": format!("oxispec-theme-{}", name.to_lowercase().replace('_', "-")),
            "private": true,
            "version": "0.0.0",
            "description": format!("The OxiSpec theme {name}, with a preview of the design system in it."),
            "scripts": {"preview": "oxispec-design preview ."},
            "devDependencies": {
                "@oxispec/design": env!("CARGO_PKG_VERSION"),
                "react": "^19.0.0",
                "react-dom": "^19.0.0",
            },
        }))?;
        std::fs::write(dir.join("package.json"), format!("{manifest}\n"))?;
        std::fs::write(dir.join(".gitignore"), "node_modules/\n")?;
    }
    outln!("{}", dir.join("theme.css").display());
    if package {
        eprintln!(
            "to look at the theme: cd {} && npm install && npm run preview",
            dir.display()
        );
    }
    if cfg.web.themes.is_none() {
        eprintln!(
            "the app lists the themes of a folder the config names: add\n\nweb:\n  themes: {DEFAULT_DIR}\n\nto .oxispec/config.yaml"
        );
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Error,
    Warning,
}

impl Level {
    fn word(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
        }
    }
}

struct Finding {
    level: Level,
    message: String,
}

/// The text without its comments.
fn without_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = match rest[start..].find("*/") {
            Some(end) => &rest[start + end + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// The tokens a style sheet sets, in order, and the names it reads with `var(...)`.
fn declarations(css: &str) -> (Vec<(String, String)>, Vec<String>) {
    let css = without_comments(css);
    let mut set = Vec::new();
    for chunk in css.split([';', '{', '}']) {
        let chunk = chunk.trim();
        if let Some((name, value)) = chunk.split_once(':')
            && name.trim().starts_with("--")
            && !name.trim().contains(char::is_whitespace)
        {
            set.push((name.trim().to_string(), value.trim().to_string()));
        }
    }
    let mut used = Vec::new();
    let mut rest = css.as_str();
    while let Some(at) = rest.find("var(") {
        rest = &rest[at + 4..];
        let name: String = rest
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if name.starts_with("--") {
            used.push(name);
        }
    }
    (set, used)
}

/// The value of a token for a theme: what it sets, else the default, following `var(--other)`.
fn resolve(
    name: &str,
    set: &BTreeMap<String, String>,
    defaults: &Design,
    depth: u8,
) -> Option<String> {
    let value = set
        .get(name)
        .cloned()
        .or_else(|| defaults.token(name).map(|t| t.value.clone()))?;
    let value = value.trim();
    if let Some(inner) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')'))
        && depth < 10
    {
        let target = inner.split(',').next().unwrap_or("").trim();
        return resolve(target, set, defaults, depth + 1);
    }
    Some(value.to_string())
}

/// A colour written as `#rgb` or `#rrggbb`, as its relative luminance.
fn luminance(colour: &str) -> Option<f64> {
    let hex = colour.strip_prefix('#')?;
    let digits: Vec<u8> = match hex.len() {
        3 => hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
            .collect::<Option<_>>()?,
        6 => (0..3)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
            .collect::<Option<_>>()?,
        _ => return None,
    };
    let [r, g, b] = [0, 1, 2].map(|i| {
        let c = f64::from(digits[i]) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    Some(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

/// The pairs that are read against each other, and the least ratio each needs.
const PAIRS: &[(&str, &str, f64)] = &[
    ("--text", "--surface", 4.5),
    ("--text", "--surface-raised", 4.5),
    ("--text", "--surface-sunken", 4.5),
    ("--text-muted", "--surface", 4.5),
    ("--text-muted", "--surface-sunken", 4.5),
    ("--text-on-accent", "--accent", 4.5),
    ("--text-on-accent", "--accent-hover", 4.5),
    ("--accent", "--surface", 4.5),
    ("--accent-hover", "--surface", 4.5),
    ("--focus-ring", "--surface", 3.0),
    ("--status-draft", "--surface", 4.5),
    ("--status-proposed", "--surface", 4.5),
    ("--status-accepted", "--surface", 4.5),
    ("--status-deprecated", "--surface", 4.5),
    ("--type-requirement", "--surface", 4.5),
    ("--type-adr", "--surface", 4.5),
    ("--type-test-case", "--surface", 4.5),
    ("--type-risk", "--surface", 4.5),
];

fn check_theme(dir: &Path, id: &str, design: &Design) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut add = |level: Level, message: String| found.push(Finding { level, message });
    match std::fs::read_to_string(dir.join("theme.json")) {
        Err(_) => add(Level::Error, "theme.json: there is none".into()),
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Err(e) => add(Level::Error, format!("theme.json: not JSON: {e}")),
            Ok(info) => {
                if !["light", "dark"].contains(&info["mode"].as_str().unwrap_or("")) {
                    add(
                        Level::Error,
                        "theme.json: `mode` has to be `light` or `dark`".into(),
                    );
                }
            }
        },
    }
    if !webhost::is_theme_id(id) {
        add(
            Level::Error,
            "the folder name has to be letters, digits, `-` and `_`".into(),
        );
    }
    let Ok(css) = std::fs::read_to_string(dir.join("theme.css")) else {
        add(Level::Error, "theme.css: there is none".into());
        return found;
    };
    let selector = [
        format!("data-theme=\"{id}\""),
        format!("data-theme='{id}'"),
        format!("data-theme={id}"),
    ];
    if !selector.iter().any(|s| css.contains(s.as_str())) {
        add(
            Level::Error,
            format!(
                "theme.css: no rule uses `:root[data-theme=\"{id}\"]`, so the theme never applies"
            ),
        );
    }
    let (set, used) = declarations(&css);
    let mut seen = Vec::new();
    for (name, _) in &set {
        if design.token(name).is_none() && !seen.contains(name) {
            seen.push(name.clone());
            add(
                Level::Error,
                format!("theme.css: `{name}` is not a token of the design system"),
            );
        }
    }
    for name in &used {
        if design.token(name).is_none() && !seen.contains(name) {
            seen.push(name.clone());
            add(
                Level::Error,
                format!("theme.css: `var({name})` is not a token of the design system"),
            );
        }
    }
    let values: BTreeMap<String, String> = set.into_iter().collect();
    for token in design.tokens.iter().filter(|t| t.semantic) {
        if !values.contains_key(&token.name) {
            add(
                Level::Warning,
                format!(
                    "theme.css: `{}` is not set, so it has the default of the design system ({})",
                    token.name, token.value
                ),
            );
        }
    }
    let mut unreadable: Vec<&str> = Vec::new();
    for (fore, back, least) in PAIRS {
        let colour = |name: &str| resolve(name, &values, design, 0);
        let (Some(f), Some(b)) = (colour(fore), colour(back)) else {
            continue;
        };
        match (luminance(&f), luminance(&b)) {
            (Some(lf), Some(lb)) => {
                let ratio = (lf.max(lb) + 0.05) / (lf.min(lb) + 0.05);
                if ratio < *least {
                    add(
                        Level::Error,
                        format!(
                            "contrast: `{fore}` on `{back}` is {ratio:.2} to 1, and needs {least} to 1 to be read"
                        ),
                    );
                }
            }
            (lf, lb) => {
                for (name, lum, value) in [(*fore, lf, &f), (*back, lb, &b)] {
                    if lum.is_none() && !unreadable.contains(&name) {
                        unreadable.push(name);
                        add(
                            Level::Warning,
                            format!(
                                "contrast: the colour of `{name}` ({value}) cannot be read, so it was not checked"
                            ),
                        );
                    }
                }
            }
        }
    }
    found
}

// spec: REQ-WEB-0023
/// Checks one theme of the project, or all of them. Returns whether there is no error.
pub fn check(root: &Path, name: Option<&str>, json: bool) -> Result<bool> {
    let cfg = config::load(root)?;
    let dir = themes_dir(root, &cfg);
    let design = Design::load()?;
    let ids: Vec<String> = match name {
        Some(id) => {
            if !dir.join(id).is_dir() {
                bail!("there is no theme `{id}` in {}", dir.display());
            }
            vec![id.to_string()]
        }
        None => {
            let mut ids: Vec<String> = std::fs::read_dir(&dir)
                .with_context(|| format!("there is no folder of themes at {}", dir.display()))?
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| !n.starts_with('.'))
                .collect();
            ids.sort();
            ids
        }
    };
    let mut all = Vec::new();
    let (mut errors, mut warnings) = (0, 0);
    for id in &ids {
        let findings = check_theme(&dir.join(id), id, &design);
        errors += findings.iter().filter(|f| f.level == Level::Error).count();
        warnings += findings
            .iter()
            .filter(|f| f.level == Level::Warning)
            .count();
        all.push((id, findings));
    }
    if json {
        let themes: Vec<Value> = all
            .iter()
            .map(|(id, findings)| {
                json!({
                    "theme": id,
                    "findings": findings.iter().map(|f| json!({"severity": f.level.word(), "message": f.message})).collect::<Vec<_>>(),
                })
            })
            .collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "schema_version": oxispec_core::OUTPUT_SCHEMA_VERSION,
                "errors": errors,
                "warnings": warnings,
                "themes": themes,
            }))?
        );
    } else {
        for (id, findings) in &all {
            for f in findings {
                outln!("{}: {}: {}", f.level.word(), id, f.message);
            }
        }
        outln!(
            "{} themes checked: {errors} errors, {warnings} warnings",
            ids.len()
        );
    }
    Ok(errors == 0)
}
