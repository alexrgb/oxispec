//! Everything that asks git. The core crate never runs a process.

use std::collections::BTreeSet;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use anyhow::{Context, Result, bail};
use oxispec_core::Graph;
use oxispec_core::parse::parse_file_text;
use oxispec_core::trace::{self, Scan};

/// A commit that a name such as `main`, `v1.0` or `date:2026-01-31` points at.
#[derive(Debug, Clone)]
pub struct Revision {
    pub oid: String,
    pub short: String,
    pub subject: String,
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.short, self.subject)
    }
}

/// One commit in the history of a file.
#[derive(Debug, Clone)]
pub struct Commit {
    pub oid: String,
    pub short: String,
    pub author: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub subject: String,
    /// Where the file was at this commit, relative to the project root.
    pub path: PathBuf,
}

/// The markdown files that differ from a base, relative to the project root.
#[derive(Debug, Default)]
pub struct Changes {
    pub paths: BTreeSet<PathBuf>,
    /// IDs the changed files had at the base. A deleted or renamed node is
    /// only known by its old ID.
    pub old_ids: BTreeSet<String>,
}

fn git(root: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .context("cannot run git; is it installed and on PATH?")
}

fn git_stdout(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = git(root, args)?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

fn git_text(root: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&git_stdout(root, args)?)
        .trim()
        .to_string())
}

/// Splits git's NUL separated output into names.
fn names(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
}

pub fn require_repository(root: &Path, what: &str) -> Result<()> {
    let inside = git(root, &["rev-parse", "--is-inside-work-tree"])?;
    if !inside.status.success() {
        bail!(
            "`{what}` needs a git repository, and {} is not inside one",
            root.display()
        );
    }
    Ok(())
}

/// The path from the top of the repository to the project root, with a
/// trailing slash, or an empty string when they are the same folder.
pub fn prefix(root: &Path) -> Result<String> {
    git_text(root, &["rev-parse", "--show-prefix"])
}

/// The commit that `name` points at, if there is one.
fn commit_of(root: &Path, name: &str) -> Result<Option<String>> {
    let spec = format!("{name}^{{commit}}");
    let out = git(root, &["rev-parse", "--verify", "--quiet", &spec])?;
    Ok(out
        .status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

pub fn has_commits(root: &Path) -> Result<bool> {
    Ok(commit_of(root, "HEAD")?.is_some())
}

/// Turns what a person typed into a commit. Accepts anything git does (a
/// branch, a tag, `HEAD~3`, a hash), `date:YYYY-MM-DD` for the last commit
/// on or before that day, and a spec release tag without its `specs-` prefix.
// spec: REQ-REVISIONS-0001
pub fn resolve_rev(root: &Path, spec: &str) -> Result<Revision> {
    require_repository(root, "history commands")?;
    let oid = if let Some(date) = spec.strip_prefix("date:") {
        let looks_like_a_date = date.len() == 10
            && date.chars().enumerate().all(|(i, c)| {
                if i == 4 || i == 7 {
                    c == '-'
                } else {
                    c.is_ascii_digit()
                }
            });
        if !looks_like_a_date {
            bail!("a date looks like date:2026-01-31, not `{spec}`");
        }
        let before = format!("--before={date} 23:59:59");
        let found = git_text(root, &["rev-list", "-1", &before, "HEAD"])?;
        if found.is_empty() {
            bail!("no commit on or before {date}");
        }
        found
    } else {
        match commit_of(root, spec)? {
            Some(oid) => oid,
            None => commit_of(root, &format!("specs-{spec}"))?
                .with_context(|| format!("unknown revision `{spec}`"))?,
        }
    };
    let described = git_text(root, &["log", "-1", "--format=%h%x1f%s", &oid])?;
    let (short, subject) = described.split_once('\x1f').unwrap_or((&oid, ""));
    Ok(Revision {
        short: short.to_string(),
        subject: subject.to_string(),
        oid,
    })
}

/// How many commits lead up to a revision, itself included. On one line of
/// history a later commit always has the larger number.
pub fn commit_count(root: &Path, rev: &str) -> Result<u64> {
    let text = git_text(root, &["rev-list", "--count", rev])?;
    text.parse()
        .with_context(|| format!("git gave `{text}` for the commit count of {rev}"))
}

/// The commit where the current branch left `base`, so that a pull request
/// is compared with the state it branched from and not with newer work on `base`.
pub fn merge_base(root: &Path, base: &str) -> Result<Revision> {
    require_repository(root, "ci")?;
    if commit_of(root, base)?.is_none() {
        bail!(
            "unknown base `{base}`; choose one with --base. In CI, fetch the history first (for GitHub Actions: `fetch-depth: 0` on actions/checkout)"
        );
    }
    let out = git(root, &["merge-base", base, "HEAD"])?;
    let oid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || oid.is_empty() {
        bail!(
            "`{base}` and HEAD share no history, or the history is shallow; fetch more (for GitHub Actions: `fetch-depth: 0`)"
        );
    }
    resolve_rev(root, &oid)
}

/// The files of a revision below `root`: each path relative to it, with the ID of its content.
///
/// Read the content by that ID. Asked for `<commit>:<path>`, git searches the folders for each
/// file, which grows with the square of the number of files.
pub fn files_at(root: &Path, revision: &Revision) -> Result<Vec<(String, String)>> {
    let listing = git_stdout(root, &["ls-tree", "-r", "-z", &revision.oid])?;
    // Each entry is `<mode> <type> <id>\t<path>`. A submodule is not a `blob`.
    Ok(names(&listing)
        .filter_map(|entry| {
            let (about, path) = entry.split_once('\t')?;
            let mut fields = about.split(' ').skip(1);
            let kind = fields.next()?;
            let id = fields.next()?;
            (kind == "blob").then(|| (path.to_string(), id.to_string()))
        })
        .collect())
}

/// Reads git objects, such as `<commit>:<path>`, with one `git cat-file`
/// process. An object that does not exist gives `None`.
pub fn read_objects(root: &Path, specs: &[String]) -> Result<Vec<Option<Vec<u8>>>> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("cannot run git; is it installed and on PATH?")?;
    let mut stdin = child.stdin.take().context("git has no input pipe")?;
    // Written from another thread so a long list cannot fill the pipes and stall.
    let requests = specs.join("\n") + "\n";
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(requests.as_bytes());
    });

    let mut out = BufReader::new(child.stdout.take().context("git has no output pipe")?);
    let mut results = Vec::with_capacity(specs.len());
    for _ in specs {
        let mut header = String::new();
        if out.read_line(&mut header)? == 0 {
            bail!("git cat-file stopped early");
        }
        let header = header.trim_end();
        if header.ends_with(" missing") {
            results.push(None);
            continue;
        }
        let size: usize = header
            .rsplit(' ')
            .next()
            .and_then(|s| s.parse().ok())
            .with_context(|| format!("unexpected output from git cat-file: {header}"))?;
        let mut content = vec![0u8; size];
        out.read_exact(&mut content)?;
        let mut newline = [0u8; 1];
        out.read_exact(&mut newline)?;
        results.push(Some(content));
    }
    let _ = writer.join();
    let _ = child.wait();
    Ok(results)
}

/// Hidden files and folders are not specs, as when reading the working tree.
fn is_hidden(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('.'))
}

/// The specs as they were at a revision, with the projects its links name as they were then.
// spec: REQ-PROJECT-0008
pub fn graph_at(root: &Path, revision: &Revision) -> Result<Graph> {
    let (graph, _) = plain_graph_at(root, revision)?;
    let mut found = std::collections::BTreeMap::new();
    for namespace in oxispec_core::products::namespaces(&graph) {
        let Some(dir) = oxispec_core::products::target_dir(root, &namespace) else {
            continue;
        };
        // A project of another repository, or one that was not there yet, stays unresolved.
        if let Ok((other, true)) = plain_graph_at(&dir, revision) {
            found.insert(namespace, other);
        }
    }
    Ok(if found.is_empty() {
        graph
    } else {
        graph.with_externals(found)
    })
}

/// The graph of one project at a revision, and whether the project had a config then.
fn plain_graph_at(root: &Path, revision: &Revision) -> Result<(Graph, bool)> {
    let all = files_at(root, revision)?;
    let configured = all.iter().any(|(n, _)| n == ".oxispec/config.yaml");
    // The folders of products, which have a project of their own.
    let products: Vec<&str> = all
        .iter()
        .filter_map(|(n, _)| n.strip_suffix("/.oxispec/config.yaml"))
        .collect();
    let (files, ids): (Vec<String>, Vec<String>) = all
        .iter()
        .filter(|(n, _)| n.ends_with(".md") && !is_hidden(n) && !n.contains('\n'))
        .filter(|(n, _)| {
            !products
                .iter()
                .any(|p| n.strip_prefix(p).is_some_and(|rest| rest.starts_with('/')))
        })
        .cloned()
        .unzip();
    let contents = read_objects(root, &ids)?;
    let pairs: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .zip(contents)
        .filter_map(|(name, content)| content.map(|bytes| (name, bytes)))
        .collect();
    // The rows and sections that `sources:` reads, found in the same files. The settings are the
    // ones the project has now, since the config of the revision may not have them yet. The same
    // goes for `ignore:`, `ids:`, `external:` and `types:`: read otherwise than the working tree, an
    // unchanged project would look changed.
    // spec: REQ-FORMAT-0010
    // spec: REQ-IDS-0004
    let config = oxispec_core::config::load(root).ok();
    let sources = config
        .as_ref()
        .map(|c| c.sources.clone())
        .unwrap_or_default();
    let refs = config
        .as_ref()
        .and_then(|c| oxispec_core::refs::Refs::new(&c.ids, &c.external).ok())
        .unwrap_or_default();
    // spec: REQ-TYPES-0003
    let types = config
        .as_ref()
        .map(oxispec_core::formats::Formats::types_only)
        .unwrap_or_default();
    let skipped = oxispec_core::index::ignored(&config.map(|c| c.ignore).unwrap_or_default());
    let sourced = if sources.is_empty() {
        None
    } else {
        let names: Vec<String> = pairs.iter().map(|(n, _)| n.clone()).collect();
        let by_name: std::collections::HashMap<&str, &[u8]> = pairs
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        Some(oxispec_core::sources::load_from(
            &sources,
            &names,
            &|name| {
                by_name
                    .get(name)
                    .and_then(|b| String::from_utf8(b.to_vec()).ok())
            },
        ))
    };
    let graph = Graph::from_sources(
        pairs
            .into_iter()
            .filter(|(name, _)| !skipped(name))
            .map(|(name, bytes)| (PathBuf::from(name), bytes)),
    );
    let graph = match sourced {
        Some((nodes, findings)) => graph.with_sourced(nodes, findings),
        None => graph,
    };
    Ok((graph.with_refs(refs).with_formats(types), configured))
}

/// The newest `limit` commits that changed a file, following it across renames.
pub fn file_history(root: &Path, start: &str, path: &Path, limit: usize) -> Result<Vec<Commit>> {
    if start == "HEAD" && !has_commits(root)? {
        return Ok(Vec::new());
    }
    let path = path.to_string_lossy().replace('\\', "/");
    let max = format!("-n{limit}");
    let out = git_stdout(
        root,
        &[
            "-c",
            "core.quotepath=off",
            "log",
            "--follow",
            &max,
            "--format=%x1e%H%x1f%h%x1f%an%x1f%as%x1f%s",
            "--name-only",
            start,
            "--",
            &path,
        ],
    )?;
    let text = String::from_utf8_lossy(&out);
    let mut commits = Vec::new();
    for record in text.split('\x1e').filter(|r| !r.trim().is_empty()) {
        let mut lines = record.lines();
        let fields: Vec<&str> = lines.next().unwrap_or("").split('\x1f').collect();
        let [oid, short, author, date, subject] = fields[..] else {
            continue;
        };
        let name = lines
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or(path.as_str());
        commits.push(Commit {
            oid: oid.to_string(),
            short: short.to_string(),
            author: author.to_string(),
            date: date.to_string(),
            subject: subject.to_string(),
            path: PathBuf::from(name),
        });
    }
    Ok(commits)
}

/// The text of a file at a commit, or `None` when it did not exist there.
pub fn file_at(root: &Path, oid: &str, path: &Path) -> Result<Option<Vec<u8>>> {
    let spec = format!(
        "{oid}:{}{}",
        prefix(root)?,
        path.to_string_lossy().replace('\\', "/")
    );
    Ok(read_objects(root, &[spec])?.remove(0))
}

/// The trace annotations in the files of a revision, read the way
/// `scan_tree` reads the working tree: no markdown, hidden or excluded files,
/// nothing over the size limit or not UTF-8.
pub fn scan_at(
    root: &Path,
    revision: &Revision,
    config: &oxispec_core::config::TraceConfig,
) -> Result<Scan> {
    let exclusions = trace::exclusions(root, &config.exclude)?;
    let languages = oxispec_core::languages::Languages::from_config(config)
        .map_err(|e| anyhow::anyhow!("invalid trace settings: {e}"))?;
    let files: Vec<(String, String)> = files_at(root, revision)?
        .into_iter()
        .filter(|(n, _)| {
            !n.contains('\n')
                && trace::is_scanned(&exclusions, Path::new(n))
                && languages.wants(Path::new(n))
        })
        .collect();
    let mut scan = Scan::default();
    // Read in batches, so a large repository is never held in memory whole.
    for batch in files.chunks(2000) {
        let ids: Vec<String> = batch.iter().map(|(_, id)| id.clone()).collect();
        for ((name, _), content) in batch.iter().zip(read_objects(root, &ids)?) {
            let Some(bytes) = content.filter(|b| b.len() <= trace::MAX_SCANNED_BYTES) else {
                continue;
            };
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            scan.files += 1;
            scan.annotations
                .extend(trace::scan_text_with(Path::new(name), &text, &languages));
        }
    }
    scan.annotations
        .sort_by(|a, b| (&a.path, a.line, &a.target).cmp(&(&b.path, b.line, &b.target)));
    Ok(scan)
}

/// Markdown files that differ from `base` in the working tree (staged,
/// unstaged and untracked), and the IDs those files had at `base`.
///
/// In a repository with no commits yet, `HEAD` does not exist, so every
/// tracked or untracked file counts as changed.
pub fn changes(root: &Path, base: &str) -> Result<Changes> {
    require_repository(root, "check --changed")?;
    let base_commit = commit_of(root, base)?;

    let mut all: BTreeSet<String> = BTreeSet::new();
    if base_commit.is_some() {
        let diff = git_stdout(
            root,
            &["diff", "--name-only", "-z", "--relative", base, "--"],
        )?;
        all.extend(names(&diff));
    } else if base == "HEAD" {
        all.extend(names(&git_stdout(root, &["ls-files", "-z", "--cached"])?));
    } else {
        bail!("unknown git ref `{base}`");
    }
    let untracked = git_stdout(root, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    all.extend(names(&untracked));
    let files: Vec<String> = all.into_iter().filter(|n| n.ends_with(".md")).collect();

    let mut changes = Changes::default();
    if let Some(oid) = base_commit {
        let prefix = prefix(root)?;
        let specs: Vec<String> = files.iter().map(|n| format!("{oid}:{prefix}{n}")).collect();
        let skipped = oxispec_core::index::ignored(
            &oxispec_core::config::load(root)
                .map(|c| c.ignore)
                .unwrap_or_default(),
        );
        for (name, content) in files.iter().zip(read_objects(root, &specs)?) {
            if skipped(name) {
                continue;
            }
            let text = content.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            if let Some(text) = text
                && let (Some(node), _) = parse_file_text(Path::new(name), &text)
            {
                changes.old_ids.insert(node.id);
            }
        }
    }
    changes.paths.extend(files.into_iter().map(PathBuf::from));
    Ok(changes)
}

/// Files among `paths` that have changes which are not committed: edited,
/// staged, or not tracked yet. Rolling these back would lose that work.
pub fn dirty_paths(root: &Path, paths: &[PathBuf]) -> Result<Vec<String>> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<String> = ["status", "--porcelain", "-z", "--untracked-files=all", "--"]
        .map(String::from)
        .to_vec();
    args.extend(paths.iter().map(|p| p.to_string_lossy().replace('\\', "/")));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = git_stdout(root, &args)?;
    // Entries look like `XY path`. A rename adds a second entry with only a path.
    Ok(names(&out)
        .filter(|e| e.as_bytes().get(2) == Some(&b' '))
        .map(|e| e[3..].to_string())
        .collect())
}

/// How many markdown files have changes that are not committed.
pub fn uncommitted_spec_files(root: &Path) -> Result<usize> {
    Ok(dirty_paths(root, &[PathBuf::from("*.md")])?.len())
}

/// Spec release tags are git tags with this prefix, as in docs/versioning.md.
pub const TAG_PREFIX: &str = "specs-";

#[derive(Debug, Clone)]
pub struct SpecTag {
    /// The name without the prefix, as you type it.
    pub name: String,
    pub tag: String,
    pub commit: String,
    pub date: String,
    pub message: String,
}

/// Creates the annotated tag `specs-<name>` at a commit.
pub fn create_tag(root: &Path, name: &str, oid: &str, message: &str) -> Result<String> {
    let tag = format!("{TAG_PREFIX}{name}");
    let refname = format!("refs/tags/{tag}");
    if !git(root, &["check-ref-format", &refname])?.status.success() {
        bail!("`{name}` is not a valid tag name");
    }
    let exists = git(root, &["rev-parse", "--verify", "--quiet", &refname])?;
    if exists.status.success() {
        bail!("the tag {tag} already exists; tags are never moved, so pick a new name");
    }
    let out = git(root, &["tag", "-a", "-m", message, &tag, oid])?;
    if !out.status.success() {
        bail!(
            "git could not create the tag: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(tag)
}

/// All spec tags, newest first.
pub fn list_tags(root: &Path) -> Result<Vec<SpecTag>> {
    let pattern = format!("refs/tags/{TAG_PREFIX}*");
    let listing = git_text(
        root,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:strip=2)%1f%(creatordate:short)%1f%(contents:subject)",
            &pattern,
        ],
    )?;
    let mut tags = Vec::new();
    for line in listing.lines().filter(|l| !l.is_empty()) {
        let mut fields = line.split('\x1f');
        let tag = fields.next().unwrap_or("").to_string();
        let date = fields.next().unwrap_or("").to_string();
        let message = fields.next().unwrap_or("").to_string();
        let commit = git_text(
            root,
            &["rev-parse", "--short", &format!("{tag}^{{commit}}")],
        )?;
        tags.push(SpecTag {
            name: tag.strip_prefix(TAG_PREFIX).unwrap_or(&tag).to_string(),
            tag,
            commit,
            date,
            message,
        });
    }
    Ok(tags)
}

/// The name git has for the current user (`user.name`), if any.
pub fn user_name(root: &Path) -> Result<Option<String>> {
    let out = git(root, &["config", "user.name"])?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((out.status.success() && !name.is_empty()).then_some(name))
}
