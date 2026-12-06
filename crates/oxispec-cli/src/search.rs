//! `oxispec search`: full-text search over the nodes.

use std::path::Path;

use anyhow::{Result, bail};
use oxispec_core::embedding::Embedder;
use oxispec_core::search::{NewWords, SearchQuery, WordsWanted, search, words_scan};
use oxispec_core::vectors;
use oxispec_core::{OUTPUT_SCHEMA_VERSION, config, index};
use serde_json::json;

pub struct SearchOptions {
    pub all_products: bool,
    pub query: String,
    pub ty: Vec<String>,
    pub status: Option<String>,
    pub limit: usize,
    pub rebuild: bool,
    pub no_vectors: bool,
    pub json: bool,
    pub cache: bool,
}

// spec: REQ-PROJECT-0009
pub fn search_command(root: &Path, options: &SearchOptions) -> Result<()> {
    config::load(root)?;
    if options.query.trim().is_empty() {
        bail!("give some words to search for");
    }
    let projects = if options.all_products {
        crate::scope::projects(root)
    } else {
        vec![(".".to_string(), root.to_path_buf())]
    };
    let mut hits = Vec::new();
    let mut top_stats = None;
    for (product, dir) in &projects {
        let graph = index::load(dir, options.cache).0;
        let query = SearchQuery {
            text: options.query.clone(),
            types: options.ty.clone(),
            status: options.status.clone(),
            limit: options.limit,
        };
        let embedder = if options.no_vectors || options.all_products {
            None
        } else {
            match Embedder::of_user() {
                Ok(e) => e,
                Err(why) => {
                    eprintln!("warning: vectors are not used: {why}");
                    None
                }
            }
        };
        let mut asked = query.clone();
        if embedder.is_some() {
            // Results by words and by vectors are merged, so more than the limit are read.
            asked.limit = options.limit * 3;
        }
        let (mut found, stats) = search(dir, &graph, options.cache, options.rebuild, &asked)?;
        if let Some(e) = &embedder {
            let words = std::mem::take(&mut found);
            found = match vectors::fuse(dir, e, &query, words.clone(), options.limit) {
                Ok(h) => h,
                Err(why) => {
                    eprintln!("warning: vectors are not used: {why}");
                    words.into_iter().take(options.limit).collect()
                }
            };
        }
        if top_stats.is_none() {
            top_stats = Some(stats);
        }
        hits.extend(found.into_iter().map(|h| (product.clone(), h)));
    }
    let stats = top_stats.unwrap_or_default();

    if options.json {
        let hits: Vec<_> = hits
            .iter()
            .map(|(product, hit)| {
                let mut value = serde_json::to_value(hit).unwrap_or_default();
                if options.all_products {
                    value["product"] = product.clone().into();
                }
                value
            })
            .collect();
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "query": options.query,
            "index": stats,
            "hits": hits,
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if stats.changed() > 0 {
        eprintln!(
            "updated the search index ({} added, {} changed, {} removed)",
            stats.added, stats.updated, stats.removed
        );
    }
    if hits.is_empty() {
        outln!("no matches");
    }
    for (product, hit) in &hits {
        // A document that is not a node has no ID: it is named by its file.
        let id = hit
            .id
            .clone()
            .unwrap_or_else(|| hit.path.display().to_string());
        let name = if options.all_products && product != "." {
            format!("{product}:{id}")
        } else {
            id
        };
        outln!(
            "{}  {}  {}  {}{}",
            name,
            hit.ty.as_deref().unwrap_or("document"),
            hit.status.as_deref().unwrap_or("-"),
            hit.title.as_deref().unwrap_or(""),
            if hit.partial {
                "  [partial]"
            } else if hit.semantic {
                "  [similar]"
            } else {
                ""
            }
        );
        let place = match hit.line {
            Some(line) => format!("{}:{line}", hit.path.display()),
            None => hit.path.display().to_string(),
        };
        match &hit.section {
            Some(section) => outln!("  {place}  {section}"),
            None => outln!("  {place}"),
        }
        if let Some(snippet) = &hit.snippet {
            outln!("  {snippet}");
        }
    }
    Ok(())
}

/// `oxispec search-words list`: the sections that need related words.
pub fn words_list(
    root: &Path,
    language: Option<&str>,
    state: &str,
    limit: usize,
    json: bool,
    cache: bool,
) -> Result<()> {
    config::load(root)?;
    if !["todo", "missing", "old", "current", "all"].contains(&state) {
        bail!("--state is todo, missing, old, current or all");
    }
    let graph = index::load(root, cache).0;
    let all = words_scan(root, &graph);
    if let Some(code) = language
        && !all.iter().any(|w| w.language == code)
    {
        bail!("`{code}` is not in search.document_languages or search.query_languages");
    }
    let of_language: Vec<&WordsWanted> = all
        .iter()
        .filter(|w| language.is_none_or(|l| w.language == l))
        .collect();
    let count = |s: &str| of_language.iter().filter(|w| w.state == s).count();
    let (missing, old, current) = (count("missing"), count("old"), count("current"));
    let shown: Vec<&&WordsWanted> = of_language
        .iter()
        .filter(|w| match state {
            "todo" => w.state != "current",
            "all" => true,
            s => w.state == s,
        })
        .take(limit)
        .collect();
    if json {
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "missing": missing,
            "old": old,
            "current": current,
            "sections": shown,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    println!("{missing} missing, {old} old, {current} current");
    for w in shown {
        println!(
            "\n{}: write in {}, the section is in {}: {}:{} hash {}",
            w.state, w.language, w.section_language, w.path, w.line, w.hash
        );
        if !w.section.is_empty() {
            println!("  section: {}", w.section);
        }
        for line in w.text.lines().take(12) {
            println!("  | {line}");
        }
    }
    Ok(())
}

/// `oxispec search-words add`: keep the words an agent wrote.
pub fn words_add(root: &Path, file: Option<&Path>, json: bool, cache: bool) -> Result<()> {
    config::load(root)?;
    let text = match file {
        Some(f) => std::fs::read_to_string(f)?,
        None => {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
            text
        }
    };
    let items: Vec<NewWords> = serde_json::from_str(&text).map_err(|e| {
        anyhow::anyhow!(
            "expected a JSON array of {{path, language, section, part, hash, words}}: {e}"
        )
    })?;
    let graph = index::load(root, cache).0;
    let kept = oxispec_core::search::words_add(root, &graph, &items)?;
    if json {
        println!(
            "{}",
            json!({"schema_version": OUTPUT_SCHEMA_VERSION, "kept": kept})
        );
    } else {
        println!("kept the words of {kept} sections");
    }
    Ok(())
}

/// `oxispec index --vectors`: make the vectors that are missing or old.
pub fn vectors_command(root: &Path, rebuild: bool, dry_run: bool, json: bool) -> Result<()> {
    let embedder = Embedder::of_user()
        .map_err(|e| anyhow::anyhow!(e))?
        .ok_or_else(|| {
            anyhow::anyhow!(
                "no embedding command is set: put `embedding: {{command: [...], model: ...}}` in your own settings ({}). The oxispec-setup-vectors skill does it",
                oxispec_core::embedding::settings_path()
                    .map_or("the user settings file".to_string(), |p| p.display().to_string())
            )
        })?;
    if rebuild && !dry_run {
        vectors::remove(root);
    }
    let graph = index::load(root, true).0;
    let plan = vectors::plan(root, &graph, &embedder);
    if !json {
        outln!(
            "{} of {} sections have no vector or an old one ({} characters); the text of each goes to `{}`",
            plan.to_embed,
            plan.sections,
            plan.characters,
            embedder.command().join(" ")
        );
    }
    if dry_run || plan.to_embed == 0 && !rebuild {
        if json {
            println!(
                "{}",
                json!({"schema_version": OUTPUT_SCHEMA_VERSION, "plan": plan, "embedded": 0})
            );
        }
        return Ok(());
    }
    let mut last = 0;
    let built = vectors::build(root, &graph, &embedder, &mut |done, total| {
        if !json && total > 0 && (done == total || done / 1000 > last / 1000) {
            outln!("  {done} of {total}");
        }
        last = done;
    })
    .map_err(|e| anyhow::anyhow!(e))?;
    if json {
        println!(
            "{}",
            json!({"schema_version": OUTPUT_SCHEMA_VERSION, "plan": plan, "embedded": built.embedded, "kept": built.kept, "dropped": built.dropped})
        );
    } else {
        outln!(
            "made {} vectors, kept {}, dropped {}",
            built.embedded,
            built.kept,
            built.dropped
        );
    }
    Ok(())
}
