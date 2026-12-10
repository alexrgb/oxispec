//! `oxispec site`: a static site from the specs, for one revision or for
//! the working tree and every release.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use oxispec_core::release::Version;
use oxispec_core::site::{ForeignRef, Page, Previous, STYLE, SiteOptions, VersionLink, render};
use oxispec_core::{Graph, Node, config, index};

use crate::git::{self, Revision};

/// Gives the text of a node's file.
type TextOf = Box<dyn Fn(&Node) -> Option<String>>;

pub struct SiteArgs {
    pub out: PathBuf,
    pub at: Option<String>,
    pub title: Option<String>,
    /// The working tree as `latest`, and a folder for each spec tag.
    pub releases: bool,
    pub cache: bool,
}

/// The text of every node file at a revision, by path.
fn texts_at(root: &Path, revision: &Revision, graph: &Graph) -> Result<HashMap<PathBuf, String>> {
    let files: HashMap<String, String> = git::files_at(root, revision)?.into_iter().collect();
    let (paths, ids): (Vec<&PathBuf>, Vec<String>) = graph
        .nodes
        .iter()
        .filter_map(|n| {
            let name = n.path.to_string_lossy().replace('\\', "/");
            Some((&n.path, files.get(&name)?.clone()))
        })
        .unzip();
    let contents = git::read_objects(root, &ids)?;
    Ok(paths
        .into_iter()
        .zip(contents)
        .filter_map(|(path, bytes)| {
            Some((path.clone(), String::from_utf8_lossy(&bytes?).into_owned()))
        })
        .collect())
}

/// Runs `work` on parts of `items` on a few threads at once. A site is a file read and a file
/// written for each node, and both mostly wait for the disk.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&[T]) -> R + Sync) -> Vec<R> {
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    std::thread::scope(|scope| {
        let work = &work;
        let handles: Vec<_> = items
            .chunks(items.len().div_ceil(workers).max(1))
            .map(|part| scope.spawn(move || work(part)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// The text of every node file in the working tree, by path.
fn working_texts(root: &Path, graph: &Graph) -> TextOf {
    let paths: BTreeSet<&PathBuf> = graph.nodes.iter().map(|n| &n.path).collect();
    let paths: Vec<&PathBuf> = paths.into_iter().collect();
    let texts: HashMap<PathBuf, String> = in_parallel(&paths, |part| {
        part.iter()
            .filter_map(|&p| Some((p.clone(), fs::read_to_string(root.join(p)).ok()?)))
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    Box::new(move |n: &Node| texts.get(&n.path).cloned())
}

/// Removes the pages of an earlier build, and nothing else.
fn clear_pages(dir: &Path) -> Result<()> {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let generated =
                path.extension().is_some_and(|e| e == "html") || path.ends_with("style.css");
            if generated && path.is_file() {
                fs::remove_file(&path)
                    .with_context(|| format!("cannot remove {}", path.display()))?;
            }
        }
    }
    Ok(())
}

fn write_pages(dir: &Path, pages: &[Page]) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    clear_pages(dir)?;
    fs::write(dir.join("style.css"), STYLE)?;
    // Pages whose names differ only in case are one file on some systems. One thread writes
    // them, in order, so that the same one wins every time.
    let mut files: BTreeMap<String, Vec<&Page>> = BTreeMap::new();
    for page in pages {
        files
            .entry(page.path.to_lowercase())
            .or_default()
            .push(page);
    }
    let files: Vec<Vec<&Page>> = files.into_values().collect();
    in_parallel(&files, |part| {
        part.iter().flatten().try_for_each(|page| {
            fs::write(dir.join(&page.path), &page.html)
                .with_context(|| format!("cannot write {}", dir.join(&page.path).display()))
        })
    })
    .into_iter()
    .collect()
}

/// A folder name for a tag: the same rule as for page names, without the extension.
fn dir_name(tag: &str) -> String {
    tag.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn title_of(root: &Path, given: Option<&str>) -> String {
    given.map(str::to_string).unwrap_or_else(|| {
        root.canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Specs".to_string())
    })
}

fn guard_out(root: &Path, out: &Path) -> Result<()> {
    let (root, out) = (
        root.canonicalize()?,
        fs::canonicalize(out).unwrap_or_else(|_| out.to_path_buf()),
    );
    if out == root {
        bail!("--out must be a folder of its own, not the project folder");
    }
    Ok(())
}

// spec: REQ-SITE-0001
// spec: REQ-SITE-0002
// spec: REQ-SITE-0003
/// The states of test cases in the working tree, from the tests in code, the imported results
/// and the runs. `None` without the `tests` module.
// spec: REQ-TESTCASE-0007
fn working_states(
    root: &Path,
    graph: &Graph,
) -> Result<Option<std::collections::BTreeMap<String, oxispec_core::results::Status>>> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        return Ok(None);
    }
    let scan = oxispec_core::trace::scan_tree_with(root, &cfg.trace)?;
    Ok(Some(oxispec_core::results::scenario_status(
        graph,
        &scan.annotations,
        &oxispec_core::results::load(root)?.unwrap_or_default(),
    )))
}

pub fn site_command(root: &Path, args: &SiteArgs) -> Result<()> {
    config::load(root)?;
    guard_out(root, &args.out)?;
    let title = title_of(root, args.title.as_deref());
    let nested = oxispec_core::products::find(root);
    if !nested.is_empty() {
        if args.releases || args.at.is_some() {
            bail!(
                "this project has products, which are built from the working tree; leave out --at and --releases"
            );
        }
        return products_site(root, args, &title, &nested);
    }
    if args.releases {
        if args.at.is_some() {
            bail!("--at builds one revision, and --releases builds all of them; use one");
        }
        return releases(root, args, &title);
    }

    let (graph, revision, text): (Graph, String, TextOf) = match &args.at {
        Some(spec) => {
            git::require_repository(root, "site --at")?;
            let rev = git::resolve_rev(root, spec)?;
            let graph = git::graph_at(root, &rev)?;
            let texts = texts_at(root, &rev, &graph)?;
            (
                graph,
                rev.to_string(),
                Box::new(move |n: &Node| texts.get(&n.path).cloned()),
            )
        }
        None => {
            let graph = index::load(root, args.cache).0;
            let texts = working_texts(root, &graph);
            (graph, "working tree".to_string(), texts)
        }
    };
    let states = match &args.at {
        Some(_) => None,
        None => working_states(root, &graph)?,
    };
    let options = SiteOptions {
        title,
        revision,
        current: None,
        versions: Vec::new(),
        previous: None,
        states,
        ..SiteOptions::default()
    };
    let pages = render(&graph, &options, &*text);
    write_pages(&args.out, &pages)?;
    outln!("wrote {} pages to {}", pages.len(), args.out.display());
    Ok(())
}

/// `latest` from the working tree, and one folder for each spec tag, with a
/// version picker on every page and each page compared with the release before.
fn releases(root: &Path, args: &SiteArgs, title: &str) -> Result<()> {
    git::require_repository(root, "site --releases")?;
    let mut tags = git::list_tags(root)?;
    // Newest first. Tags that are versions go by version. The rest go by how
    // much history leads up to them, since tags made in the same second have
    // no reliable date order.
    let mut keyed = Vec::new();
    for tag in tags.drain(..) {
        let count = git::commit_count(root, &format!("{}^{{commit}}", tag.tag))?;
        keyed.push(((Version::parse(&tag.name), count), tag));
    }
    keyed.sort_by(|a, b| b.0.cmp(&a.0));
    let tags: Vec<_> = keyed.into_iter().map(|(_, tag)| tag).collect();
    let mut versions = vec![VersionLink {
        dir: "latest".into(),
        label: "latest (working tree)".into(),
    }];
    versions.extend(tags.iter().map(|t| VersionLink {
        dir: dir_name(&t.name),
        label: t.name.clone(),
    }));
    let mut seen = std::collections::HashSet::new();
    if let Some(dup) = versions.iter().find(|v| !seen.insert(v.dir.clone())) {
        bail!("two versions would share the folder `{}`", dup.dir);
    }

    // Tags come newest first, so the release before tag `i` is tag `i + 1`.
    let mut graphs = Vec::new();
    for tag in &tags {
        let rev = git::resolve_rev(root, &tag.tag)?;
        let graph = git::graph_at(root, &rev)?;
        graphs.push((rev, graph));
    }
    let mut total = 0;
    for (i, tag) in tags.iter().enumerate() {
        let (rev, graph) = &graphs[i];
        let texts = texts_at(root, rev, graph)?;
        let previous = graphs.get(i + 1).map(|(_, g)| Previous {
            label: tags[i + 1].name.clone(),
            graph: g,
        });
        let options = SiteOptions {
            title: title.to_string(),
            revision: format!("{} ({})", tag.name, tag.commit),
            current: Some(dir_name(&tag.name)),
            versions: versions.clone(),
            previous,
            ..SiteOptions::default()
        };
        let pages = render(graph, &options, &|n: &Node| texts.get(&n.path).cloned());
        total += pages.len();
        write_pages(&args.out.join(dir_name(&tag.name)), &pages)?;
    }

    let latest = index::load(root, args.cache).0;
    let previous = graphs.first().map(|(_, g)| Previous {
        label: tags[0].name.clone(),
        graph: g,
    });
    let options = SiteOptions {
        title: title.to_string(),
        revision: "working tree".into(),
        current: Some("latest".into()),
        versions: versions.clone(),
        previous,
        states: working_states(root, &latest)?,
        ..SiteOptions::default()
    };
    let pages = render(&latest, &options, &*working_texts(root, &latest));
    total += pages.len();
    write_pages(&args.out.join("latest"), &pages)?;

    fs::create_dir_all(&args.out)?;
    fs::write(args.out.join("index.html"), root_page(title, &versions))?;
    outln!(
        "wrote {total} pages for {} versions to {}",
        versions.len(),
        args.out.display()
    );
    Ok(())
}

/// A page at the top that sends readers to the latest version and lists the others.
fn root_page(title: &str, versions: &[VersionLink]) -> String {
    use oxispec_core::site::escape;
    let mut list = String::new();
    for v in versions {
        list.push_str(&format!(
            "<li><a href=\"{}/index.html\">{}</a></li>",
            escape(&v.dir),
            escape(&v.label)
        ));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{t}</title><meta http-equiv=\"refresh\" content=\"0; url=latest/index.html\"></head><body><h1>{t}</h1><p>Versions:</p><ul>{list}</ul></body></html>\n",
        t = escape(title)
    )
}

/// One site for a monorepo: a folder for each product, built from its own project, with a
/// switcher between them on every page, and a page at the top that lists them.
// spec: REQ-SITE-0004
fn products_site(root: &Path, args: &SiteArgs, title: &str, nested: &[PathBuf]) -> Result<()> {
    use oxispec_core::products::site_dir;
    let mut entries: Vec<(String, String, PathBuf)> = Vec::new();
    if !index::load(root, args.cache).0.nodes.is_empty() {
        entries.push(("_project".into(), title.to_string(), root.to_path_buf()));
    }
    for rel in nested {
        entries.push((
            site_dir(rel),
            oxispec_core::products::slash(rel),
            root.join(rel),
        ));
    }
    let links: Vec<VersionLink> = entries
        .iter()
        .map(|(dir, label, _)| VersionLink {
            dir: dir.clone(),
            label: label.clone(),
        })
        .collect();
    let mut graphs = Vec::new();
    for (_, _, path) in &entries {
        config::load(path)?;
        graphs.push(index::load(path, args.cache).0);
    }
    // The folder of each product by the namespace that links use for it.
    let product_dirs: Vec<(String, String)> = nested
        .iter()
        .map(|rel| (oxispec_core::products::slash(rel), site_dir(rel)))
        .collect();
    let mut total = 0;
    for (i, (dir, label, path)) in entries.iter().enumerate() {
        // The nodes of the other products that link to a node of this one.
        let mut foreign: std::collections::HashMap<String, Vec<ForeignRef>> =
            std::collections::HashMap::new();
        for (j, (other_dir, other_label, _)) in entries.iter().enumerate() {
            if j == i {
                continue;
            }
            for node in &graphs[j].nodes {
                for (kind, targets) in &node.links {
                    for target in targets {
                        let Some(parsed) = oxispec_core::id::parse(target) else {
                            continue;
                        };
                        let this = product_dirs.iter().find(|(_, d)| d == dir);
                        if parsed.namespace.map(|n| n.trim_end_matches('/'))
                            == this.map(|(n, _)| n.as_str())
                        {
                            foreign
                                .entry(parsed.base.to_string())
                                .or_default()
                                .push(ForeignRef {
                                    dir: other_dir.clone(),
                                    project: other_label.clone(),
                                    id: node.id.clone(),
                                    kind: kind.clone(),
                                    title: node
                                        .title
                                        .clone()
                                        .or_else(|| {
                                            node.requirements.first().map(|r| r.name.clone())
                                        })
                                        .unwrap_or_default(),
                                });
                        }
                    }
                }
            }
        }
        let options = SiteOptions {
            title: format!("{title} / {label}"),
            revision: "working tree".into(),
            products: links.clone(),
            product: Some(dir.clone()),
            product_dirs: product_dirs.clone(),
            foreign,
            states: working_states(path, &graphs[i]).unwrap_or(None),
            ..SiteOptions::default()
        };
        let pages = render(&graphs[i], &options, &*working_texts(path, &graphs[i]));
        total += pages.len();
        write_pages(&args.out.join(dir), &pages)?;
    }
    fs::create_dir_all(&args.out)?;
    fs::write(args.out.join("index.html"), products_page(title, &links))?;
    outln!(
        "wrote {total} pages for {} products to {}",
        entries.len(),
        args.out.display()
    );
    Ok(())
}

/// The page at the top of a site of products.
fn products_page(title: &str, products: &[VersionLink]) -> String {
    use oxispec_core::site::escape;
    let mut list = String::new();
    for p in products {
        list.push_str(&format!(
            "<li><a href=\"{}/index.html\">{}</a></li>",
            escape(&p.dir),
            escape(&p.label)
        ));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{t}</title></head><body><h1>{t}</h1><p>Products:</p><ul>{list}</ul></body></html>\n",
        t = escape(title)
    )
}
