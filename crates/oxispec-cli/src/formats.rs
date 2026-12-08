//! `oxispec formats`: the format profiles a project can use.

use std::path::Path;

use anyhow::{Result, bail};
use oxispec_core::formats::{self, Profile};
use oxispec_core::{OUTPUT_SCHEMA_VERSION, config};
use serde_json::json;

fn describe(profile: &Profile, chosen: bool) -> serde_json::Value {
    let mut value = serde_json::to_value(profile).unwrap_or_default();
    value["chosen"] = chosen.into();
    value
}

// spec: REQ-FORMAT-PROFILES-0001
pub fn list(root: &Path, json: bool) -> Result<()> {
    let cfg = config::load(root)?;
    let (profiles, problems) = formats::available(&cfg);
    let chosen = |p: &Profile| cfg.formats.get(&p.ty) == Some(&p.name);
    // Types oxispec knows that no profile describes: a node of one may have any sections.
    let bare: Vec<&str> = oxispec_core::node::KNOWN_TYPES
        .iter()
        .copied()
        .filter(|ty| !profiles.iter().any(|p| p.ty == *ty))
        .collect();
    // spec: REQ-TYPES-0003
    // Only the valid entries of `types:`; `check` reports the others (E031).
    let formats = formats::Formats::from_config(&cfg);
    let valid = formats.declared();
    let declared: Vec<serde_json::Value> = valid
        .iter()
        .map(|(name, t)| {
            json!({
                "type": name,
                "description": t.description,
                "statuses": t.statuses,
                "fields": t.fields,
            })
        })
        .collect();
    if json {
        let items: Vec<_> = profiles.iter().map(|p| describe(p, chosen(p))).collect();
        let problems: Vec<_> = problems.iter().map(|p| p.message.clone()).collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "schema_version": OUTPUT_SCHEMA_VERSION,
                "profiles": items,
                "types_without_profile": bare,
                "declared_types": declared,
                "problems": problems,
            }))?
        );
        return Ok(());
    }
    for p in &profiles {
        outln!(
            "{:<18} {:<14} {:<9} {}{}",
            p.name,
            p.ty,
            if p.builtin { "built-in" } else { "project" },
            p.description,
            if chosen(p) { "  (in use)" } else { "" }
        );
    }
    if !bare.is_empty() {
        outln!(
            "\nTypes with no profile, whose sections are not checked (their own checks still apply): {}.",
            bare.join(", ")
        );
    }
    if !valid.is_empty() {
        outln!("\nTypes this project declares (`types:` in the config):");
        for (name, t) in valid {
            let mut extra = Vec::new();
            if !t.statuses.is_empty() {
                extra.push(format!("statuses: {}", t.statuses.join(", ")));
            }
            if !t.fields.is_empty() {
                extra.push(format!("fields: {}", t.fields.join(", ")));
            }
            let extra = if extra.is_empty() {
                String::new()
            } else {
                format!(" ({})", extra.join("; "))
            };
            outln!("  {name:<18} {}{extra}", t.description);
        }
    }
    for problem in &problems {
        eprintln!("{}", problem.message);
    }
    Ok(())
}

pub fn show(root: &Path, name: &str, json: bool) -> Result<()> {
    let cfg = config::load(root)?;
    let (profiles, _) = formats::available(&cfg);
    let Some(profile) = profiles.iter().find(|p| p.name == name) else {
        let known: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
        bail!("no profile named `{name}`; there are {}", known.join(", "));
    };
    let chosen = cfg.formats.get(&profile.ty) == Some(&profile.name);
    if json {
        let mut value = describe(profile, chosen);
        value["schema_version"] = OUTPUT_SCHEMA_VERSION.into();
        value["template"] = profile.template().into();
        outln!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    outln!("{} (for {} nodes)", profile.name, profile.ty);
    outln!("{}", profile.description);
    for s in &profile.sections {
        outln!(
            "  section {}{}",
            s.name,
            if s.required { " (required)" } else { "" }
        );
    }
    if let Some(style) = profile.style {
        outln!("  style: {}", style.name());
    }
    if !profile.fields.is_empty() {
        outln!("  required fields: {}", profile.fields.join(", "));
    }
    if !profile.statuses.is_empty() {
        outln!("  statuses: {}", profile.statuses.join(", "));
    }
    outln!("\ntemplate:\n{}", profile.template());
    Ok(())
}
