//! What the server hosts besides the API: the built web app, the themes of the project, and, when
//! the config names one, another front end in place of the app.
//!
//! The server renders nothing and decides nothing about the interface. It answers a request for a
//! file with the file. The files are the app, not the project, so they need no token; what the
//! project says is behind the API, which does.

use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

use anyhow::{Result, bail};
use oxispec_core::config::WebConfig;
use serde_json::{Value, json};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));
}

/// The largest file read from a folder of the project.
const MAX_FILE: u64 = 8 * 1024 * 1024;

/// A file of the built app, by path, as it is in the binary.
pub fn embedded_file(name: &str) -> Option<&'static [u8]> {
    embedded::FILES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, b)| *b)
}

/// What to answer with.
pub struct Asset {
    pub content_type: &'static str,
    pub body: Cow<'static, [u8]>,
    pub cache: &'static str,
}

pub struct Host {
    /// The folder of themes, as the config names it, under the project.
    themes: Option<PathBuf>,
    /// A front end that is hosted in place of the one in the binary.
    app_dir: Option<PathBuf>,
}

fn mime(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

/// The parts of a path after `%XX` is undone, or none when it could reach out of its folder:
/// an empty or dot part (other than none at all), a backslash, a drive, a NUL, a hidden name.
fn parts_of(path: &str) -> Option<Vec<String>> {
    let decoded = crate::webapi::percent_decode(path)?;
    if decoded.contains(['\\', '\0', ':']) {
        return None;
    }
    let mut parts = Vec::new();
    for part in decoded.split('/') {
        if part.is_empty() {
            continue;
        }
        if part.starts_with('.') {
            return None;
        }
        parts.push(part.to_string());
    }
    Some(parts)
}

/// A file inside `base`: the one `parts` name, as long as it is a plain file whose real place is
/// still under `base` (a link out of the folder is no way out of it).
fn read_inside(base: &Path, parts: &[String]) -> Option<(String, Vec<u8>)> {
    let mut path = base.to_path_buf();
    for part in parts {
        path.push(part);
    }
    let real = path.canonicalize().ok()?;
    if !real.starts_with(base.canonicalize().ok()?) {
        return None;
    }
    let meta = std::fs::metadata(&real).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let name = parts.last()?.clone();
    Some((name, std::fs::read(real).ok()?))
}

fn is_plain(path: &Path) -> bool {
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

impl Host {
    // spec: REQ-WEB-0007
    // spec: REQ-WEB-0008
    pub fn new(root: &Path, config: &WebConfig) -> Result<Host> {
        let inside = |dir: &str| {
            let path = Path::new(dir);
            if !is_plain(path) {
                bail!("`{dir}` is not a folder inside the project");
            }
            Ok(root.join(path))
        };
        let themes = config.themes.as_deref().map(inside).transpose()?;
        let app_dir = config.app_dir.as_deref().map(inside).transpose()?;
        if let Some(dir) = &app_dir
            && !dir.join("index.html").is_file()
        {
            bail!(
                "web: app_dir: {} has no index.html; it has to be a built front end",
                dir.display()
            );
        }
        Ok(Host { themes, app_dir })
    }

    /// The file for a path of the request, or `None` for a 404.
    // spec: REQ-WEB-0006
    pub fn get(&self, path: &str) -> Option<Asset> {
        let parts = parts_of(path)?;
        if parts.first().map(String::as_str) == Some("themes") {
            return self.theme(&parts[1..]);
        }
        let parts = if parts.is_empty() {
            vec!["index.html".to_string()]
        } else {
            parts
        };
        let cache = if parts.first().map(String::as_str) == Some("assets") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        if let Some(dir) = &self.app_dir {
            let (name, body) = read_inside(dir, &parts)?;
            return Some(Asset {
                content_type: mime(&name)?,
                body: Cow::Owned(body),
                cache: "no-cache",
            });
        }
        let wanted = parts.join("/");
        let (_, bytes) = embedded::FILES.iter().find(|(name, _)| *name == wanted)?;
        Some(Asset {
            content_type: mime(&wanted)?,
            body: Cow::Borrowed(bytes),
            cache,
        })
    }

    // spec: REQ-WEB-0007
    /// The themes of the project: `themes/index.json`, and the files of a theme as they are.
    fn theme(&self, parts: &[String]) -> Option<Asset> {
        let dir = self.themes.as_ref()?;
        if parts == ["index.json"] {
            return Some(Asset {
                content_type: "application/json",
                body: Cow::Owned(list_themes(dir).to_string().into_bytes()),
                cache: "no-cache",
            });
        }
        if parts.len() < 2 {
            return None;
        }
        let (name, body) = read_inside(dir, parts)?;
        Some(Asset {
            content_type: mime(&name)?,
            body: Cow::Owned(body),
            cache: "no-cache",
        })
    }
}

/// A theme needs a name that is a plain word, so it can be a folder, a URL and a CSS selector.
pub fn is_theme_id(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// What `theme.json` of a folder says, or why the folder is not a theme.
fn read_theme(dir: &Path, id: &str) -> Result<Value, String> {
    let info = std::fs::read_to_string(dir.join(id).join("theme.json"))
        .map_err(|_| "there is no theme.json".to_string())?;
    let info: Value =
        serde_json::from_str(&info).map_err(|e| format!("theme.json is not JSON: {e}"))?;
    let mode = info.get("mode").and_then(Value::as_str).unwrap_or("");
    if mode != "light" && mode != "dark" {
        return Err("theme.json needs a `mode` that is `light` or `dark`".to_string());
    }
    if !dir.join(id).join("theme.css").is_file() {
        return Err("there is no theme.css".to_string());
    }
    let name = info.get("name").and_then(Value::as_str).unwrap_or(id);
    Ok(json!({
        "id": id,
        "name": name,
        "mode": mode,
        "css": format!("themes/{id}/theme.css"),
    }))
}

/// The folders of `dir` that are themes, and for the others why not. Read each time, so a change
/// shows on the next page opened.
fn list_themes(dir: &Path) -> Value {
    let mut ids: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    ids.sort();
    let (mut themes, mut problems) = (Vec::new(), Vec::new());
    for id in ids {
        let outcome = if is_theme_id(&id) {
            read_theme(dir, &id)
        } else {
            Err("the folder name has to be letters, digits, `-` and `_`".to_string())
        };
        match outcome {
            Ok(theme) => themes.push(theme),
            Err(reason) => problems.push(json!({"theme": id, "reason": reason})),
        }
    }
    json!({"themes": themes, "problems": problems})
}
