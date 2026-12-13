use std::fs;
use std::path::Path;
use std::process::Command;

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let o = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(args)
        .current_dir(dir)
        // The settings of whoever runs the tests are not read.
        .env("OXISPEC_USER_CONFIG", "/no/such/oxispec-settings.yaml")
        // So that `oxispec tag` can create annotated tags without a global git identity.
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .output()
        .expect("binary runs");
    Out {
        code: o.status.code().expect("exit code"),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

/// Runs a command with text on its standard input.
fn run_with_input(dir: &Path, args: &[&str], input: &str) -> Out {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("binary runs");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    Out {
        code: o.status.code().expect("exit code"),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

// verifies: REQ-PROJECT-0001.S1
#[test]
fn init_new_check_show_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();

    let out = run(p, &["init", "--preset", "standard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(p.join(".oxispec/config.yaml").is_file());
    assert!(p.join("oxispec/adr").is_dir());

    let out = run(p, &["new", "requirement", "auth", "Admin session timeout"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("REQ-AUTH-0001"));
    let out = run(p, &["new", "requirement", "auth", "Password length"]);
    assert!(out.stdout.contains("REQ-AUTH-0002"));
    let out = run(p, &["new", "adr", "Use Postgres"]);
    assert!(out.stdout.contains("ADR-0001"));

    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("3 nodes checked: 0 errors"));

    // Link a requirement to the ADR, and show the reverse link.
    let file = p.join("oxispec/requirements/auth/admin-session-timeout.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  decided-by: ADR-0001\n",
        ),
    )
    .unwrap();
    assert_eq!(run(p, &["check"]).code, 0);
    let out = run(p, &["show", "ADR-0001"]);
    assert!(
        out.stdout.contains("REQ-AUTH-0001 (decided-by)"),
        "{}",
        out.stdout
    );

    // A dangling link fails the check.
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("ADR-0001", "ADR-9999")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("E002"));
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("\"errors\": 1"));
}

// verifies: REQ-PROJECT-0002.S1
#[test]
fn modules_follow_dependency_rules() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);

    let out = run(p, &["modules", "add", "tests"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("enabled: tests"));

    let out = run(p, &["modules", "remove", "specs"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("needed by tests"), "{}", out.stderr);

    assert_eq!(run(p, &["modules", "remove", "tests"]).code, 0);
    assert_eq!(run(p, &["modules", "remove", "specs"]).code, 0);

    // `new requirement` needs the specs module.
    let out = run(p, &["new", "requirement", "auth", "Anything"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("module `specs` is not enabled"));
}

// verifies: REQ-PROJECT-0002.S2
#[test]
fn init_rejects_a_preset_that_leaves_out_a_needed_module() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(
        dir.path(),
        &["init", "--preset", "specs-tests", "--without", "specs"],
    );
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("needs it"), "{}", out.stderr);
}

// verifies: REQ-PROJECT-0003.S1
#[test]
fn commands_outside_a_project_explain_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(dir.path(), &["check"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("oxispec init"));
}

/// The ID in a line like `created REQ-ORD-7K3F (specs/...)`.
fn created_id(out: &Out) -> String {
    out.stdout
        .split_whitespace()
        .nth(1)
        .expect("an id after `created`")
        .to_string()
}

fn project_with_two_requirements_and_an_adr(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    assert_eq!(
        run(p, &["new", "requirement", "auth", "Admin session timeout"]).code,
        0
    );
    assert_eq!(
        run(p, &["new", "requirement", "auth", "Password length"]).code,
        0
    );
    assert_eq!(run(p, &["new", "adr", "Use Postgres"]).code, 0);
}

// verifies: REQ-LINK-0001.S1
#[test]
fn link_command_adds_links_and_checks_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);

    let out = run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("linked REQ-AUTH-0001"),
        "{}",
        out.stdout
    );

    let out = run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("already has"), "{}", out.stdout);

    // New requirements carry a {#S1} anchor, so scenarios are linkable.
    let out = run(p, &["link", "REQ-AUTH-0002", "refines", "REQ-AUTH-0001.S1"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let out = run(p, &["show", "ADR-0001"]);
    assert!(
        out.stdout.contains("REQ-AUTH-0001 (decided-by)"),
        "{}",
        out.stdout
    );

    // The rest of the file is untouched.
    let file = p.join("oxispec/requirements/auth/admin-session-timeout.md");
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains("### Requirement: Admin session timeout"));
    assert!(text.contains("links:\n  decided-by:\n    - ADR-0001\n"));
}

// verifies: REQ-LINK-0001.S2
#[test]
fn link_command_refuses_bad_input() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);

    let cases: [(&[&str], &str); 5] = [
        (
            &["link", "REQ-AUTH-0002", "refines", "REQ-AUTH-0001.S9"],
            "scenario",
        ),
        (
            &["link", "REQ-AUTH-0002", "refines", "REQ-NOPE-0001"],
            "does not exist",
        ),
        (&["link", "REQ-AUTH-0002", "bogus", "ADR-0001"], "known"),
        (
            &["link", "REQ-AUTH-0001", "refines", "REQ-AUTH-0001"],
            "itself",
        ),
        (&["link", "REQ-NOPE-0009", "refines", "ADR-0001"], "no node"),
    ];
    for (args, expected) in cases {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stdout);
        assert!(out.stderr.contains(expected), "{args:?}: {}", out.stderr);
    }
    // Nothing was written by any of the failed attempts.
    assert_eq!(run(p, &["check"]).code, 0);
    let text = fs::read_to_string(p.join("oxispec/requirements/auth/password-length.md")).unwrap();
    assert!(!text.contains("links:"), "{text}");
}

// verifies: REQ-LINK-0003.S1
#[test]
fn check_reports_a_link_to_a_missing_scenario() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);

    let file = p.join("oxispec/requirements/auth/password-length.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-AUTH-0001.S9\n",
        ),
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("E009"), "{}", out.stdout);
    assert!(out.stdout.contains("{#S9}"), "{}", out.stdout);
}

// verifies: REQ-ROBUSTNESS-0002.S2
#[test]
fn random_ids_do_not_collide() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["init", "--id-scheme", "random"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    let first = created_id(&run(p, &["new", "requirement", "ord", "Place order"]));
    let second = created_id(&run(p, &["new", "requirement", "ord", "Cancel order"]));
    for id in [&first, &second] {
        let suffix = id
            .strip_prefix("REQ-ORD-")
            .unwrap_or_else(|| panic!("{id}"));
        assert_eq!(suffix.len(), 4, "{id}");
        assert!(
            suffix
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()),
            "{id}"
        );
    }
    assert_ne!(first, second);
    assert_eq!(run(p, &["check"]).code, 0);

    // The flag overrides the project setting.
    let out = run(
        p,
        &[
            "new",
            "requirement",
            "ord",
            "Refund order",
            "--id-scheme",
            "sequential",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("REQ-ORD-0001"), "{}", out.stdout);
}

// verifies: REQ-CHECKING-0002.S1
#[test]
fn json_output_carries_a_schema_version() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    for args in [
        &["check", "--json"][..],
        &["show", "REQ-AUTH-0001", "--json"][..],
    ] {
        let out = run(p, args);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
        assert!(
            out.stdout.contains("\"schema_version\": 1"),
            "{args:?}: {}",
            out.stdout
        );
    }
}

// verifies: REQ-PROJECT-0003.S2
#[test]
fn a_project_written_by_a_newer_oxispec_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.contains("format: 1"), "{text}");
    fs::write(&config, text.replace("format: 1", "format: 99")).unwrap();

    for args in [&["check"][..], &["new", "requirement", "a", "B"][..]] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains("format 99"), "{args:?}: {}", out.stderr);
    }
}

// verifies: REQ-PROJECT-0001.S2
#[test]
fn a_project_from_iteration_one_without_format_still_works() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join(".oxispec")).unwrap();
    fs::write(
        p.join(".oxispec/config.yaml"),
        "modules:\n- core\n- specs\ntopology: single\n",
    )
    .unwrap();
    let out = run(p, &["new", "requirement", "auth", "Login"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("REQ-AUTH-0001"));
    assert_eq!(run(p, &["check"]).code, 0);
}

// ---- local index ----

fn json(out: &Out) -> serde_json::Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// Makes every markdown file look like it was last modified an hour ago, so
/// the index trusts its size and time.
fn age_markdown_files(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
                file.set_modified(
                    std::time::SystemTime::now() - std::time::Duration::from_secs(3600),
                )
                .unwrap();
            }
        }
    }
}

// verifies: REQ-INDEX-0001.S1
#[test]
fn index_parses_files_once_and_then_reuses_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    age_markdown_files(p);

    let first = json(&run(p, &["index", "--rebuild", "--json"]));
    assert_eq!(first["schema_version"], 1);
    assert_eq!(first["files"], 3);
    assert_eq!(first["nodes"], 3);
    assert_eq!(first["parsed"], 3);
    assert_eq!(first["cache_written"], true);

    // Nothing changed: nothing is read or parsed.
    let second = json(&run(p, &["index", "--json"]));
    assert_eq!(second["parsed"], 0);
    assert_eq!(second["read"], 0);
    assert_eq!(second["reused"], 3);
    assert_eq!(second["cache_written"], false);

    // Change one file and delete another.
    let changed = p.join("oxispec/requirements/auth/password-length.md");
    let text = fs::read_to_string(&changed).unwrap();
    fs::write(&changed, format!("{text}\nMore detail.\n")).unwrap();
    fs::remove_file(p.join("oxispec/requirements/auth/admin-session-timeout.md")).unwrap();
    let third = json(&run(p, &["index", "--json"]));
    assert_eq!(third["parsed"], 1);
    assert_eq!(third["reused"], 1);
    assert_eq!(third["removed"], 1);
    assert_eq!(third["nodes"], 2);

    let human = run(p, &["index"]);
    assert_eq!(human.code, 0);
    assert!(
        human.stdout.contains("0 parsed, 2 reused, 0 removed"),
        "{}",
        human.stdout
    );
}

// verifies: REQ-INDEX-0001.S2
#[test]
fn commands_give_the_same_answers_with_and_without_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let file = p.join("oxispec/requirements/auth/password-length.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-NOPE-0001\n",
        ),
    )
    .unwrap();

    let cold = run(p, &["check"]);
    let warm = run(p, &["check"]);
    let uncached = run(p, &["check", "--no-cache"]);
    assert_eq!(cold.code, 1);
    assert_eq!(cold.stdout, warm.stdout);
    assert_eq!(cold.stdout, uncached.stdout);
    assert!(cold.stdout.contains("E002"), "{}", cold.stdout);
}

// verifies: REQ-INDEX-0001.S3
#[test]
fn no_cache_leaves_no_cache_behind_and_index_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let _ = fs::remove_dir_all(p.join(".oxispec/cache"));

    assert_eq!(run(p, &["check", "--no-cache"]).code, 0);
    assert!(!p.join(".oxispec/cache").exists());

    let out = run(p, &["index", "--no-cache"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--no-cache"), "{}", out.stderr);
}

// verifies: REQ-INDEX-0001.S4
#[test]
fn a_damaged_cache_is_replaced_without_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(run(p, &["check"]).code, 0);
    let cache = p.join(".oxispec/cache/index.json");
    assert!(cache.is_file());

    fs::write(&cache, "{ this is not json").unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let repaired = fs::read_to_string(&cache).unwrap();
    assert!(serde_json::from_str::<serde_json::Value>(&repaired).is_ok());
}

// ---- check --changed ----

fn git(dir: &Path, args: &[&str]) {
    git_env(dir, args, &[]);
}

fn git_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let out = Command::new("git")
        .envs(env.iter().copied())
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn auth_path(p: &Path, slug: &str) -> std::path::PathBuf {
    p.join("oxispec/requirements/auth")
        .join(format!("{slug}.md"))
}

/// Four nodes, committed:
/// - REQ-AUTH-0001 `a`, decided by ADR-0001
/// - REQ-AUTH-0002 `b`, refines scenario S1 of `a`
/// - REQ-AUTH-0003 `broken`, which has no scenario (an error nobody touches)
/// - ADR-0001
fn committed_project_with_an_old_error(p: &Path) {
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    for title in ["a", "b", "broken"] {
        assert_eq!(run(p, &["new", "requirement", "auth", title]).code, 0);
    }
    assert_eq!(run(p, &["new", "adr", "Use Postgres"]).code, 0);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0002", "refines", "REQ-AUTH-0001.S1"]).code,
        0
    );
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
    let broken = auth_path(p, "broken");
    let text = fs::read_to_string(&broken).unwrap();
    let without_scenario = text.split("#### Scenario:").next().unwrap().to_string();
    fs::write(&broken, without_scenario).unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "base"]);
}

// verifies: REQ-CHECKING-0001.S1
#[test]
fn check_changed_reports_only_what_the_change_touches() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    committed_project_with_an_old_error(p);

    // The old error fails a full check, but nothing has changed yet.
    assert_eq!(run(p, &["check"]).code, 1);
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("0 of 4 nodes checked"),
        "{}",
        out.stdout
    );

    // A harmless edit to `a` checks `a` and `b`, which links to it.
    let a = auth_path(p, "a");
    let original = fs::read_to_string(&a).unwrap();
    fs::write(&a, format!("{original}\nMore detail.\n")).unwrap();
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("2 of 4 nodes checked (1 changed files since HEAD"),
        "{}",
        out.stdout
    );

    // Renaming the scenario anchor breaks `b`, which did not change itself.
    fs::write(&a, original.replace("{#S1}", "{#S2}")).unwrap();
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E009"), "{}", out.stdout);
    assert!(out.stdout.contains("b.md"), "{}", out.stdout);
    assert!(
        !out.stdout.contains("E006"),
        "the old error is not reported: {}",
        out.stdout
    );

    // Deleting ADR-0001 breaks `a`, which links to it. The old ID comes from git.
    fs::write(&a, &original).unwrap();
    let adr = fs::read_dir(p.join("oxispec/adr"))
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    fs::remove_file(adr).unwrap();
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E002"), "{}", out.stdout);
    assert!(out.stdout.contains("ADR-0001"), "{}", out.stdout);
    assert!(!out.stdout.contains("E006"), "{}", out.stdout);

    let out = run(p, &["check", "--changed", "--json"]);
    let report = json(&out);
    assert_eq!(report["scope"]["base"], "HEAD");
    assert_eq!(report["scope"]["changed_files"], 1);
    assert_eq!(report["errors"], 1);
}

// verifies: REQ-CHECKING-0001.S2
#[test]
fn check_changed_can_compare_with_an_older_commit() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    committed_project_with_an_old_error(p);
    let a = auth_path(p, "a");
    let original = fs::read_to_string(&a).unwrap();
    fs::write(&a, format!("{original}\nMore detail.\n")).unwrap();
    git(p, &["commit", "-q", "-am", "edit a"]);

    let out = run(p, &["check", "--changed"]);
    assert!(
        out.stdout.contains("0 of 4 nodes checked"),
        "{}",
        out.stdout
    );
    let out = run(p, &["check", "--changed", "--base", "HEAD~1"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("2 of 4 nodes checked"),
        "{}",
        out.stdout
    );

    let out = run(p, &["check", "--changed", "--base", "no-such-ref"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("unknown git ref"), "{}", out.stderr);
}

// verifies: REQ-CHECKING-0001.S3
#[test]
fn check_changed_in_a_repository_without_commits_checks_everything() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init"]).code, 0);
    assert_eq!(run(p, &["new", "requirement", "auth", "Login"]).code, 0);
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("1 of 1 nodes checked"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-CHECKING-0001.S3
#[test]
fn check_changed_outside_a_git_repository_explains_itself() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let out = run(p, &["check", "--changed"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("git repository"), "{}", out.stderr);
}

// ---- history, diff and --at ----

fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// A repository with four commits:
/// 1. REQ-AUTH-0001 and ADR-0001 are created
/// 2. REQ-AUTH-0001 is accepted and linked to the ADR
/// 3. REQ-AUTH-0002 is added
/// 4. the file of REQ-AUTH-0001 is renamed
fn project_with_history(p: &Path) {
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    run(p, &["new", "requirement", "auth", "Admin session timeout"]);
    run(p, &["new", "adr", "Use Postgres"]);
    commit_all(p, "add the auth requirement and an adr");

    run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]);
    let file = auth_path(p, "admin-session-timeout");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("status: draft", "status: accepted")).unwrap();
    commit_all(p, "accept the timeout requirement");

    run(p, &["new", "requirement", "auth", "Password length"]);
    commit_all(p, "add password length");

    git(
        p,
        &[
            "mv",
            "oxispec/requirements/auth/admin-session-timeout.md",
            "oxispec/requirements/auth/session-timeout.md",
        ],
    );
    git(p, &["commit", "-q", "-m", "rename the file"]);
}

// verifies: REQ-HISTORY-0001.S1
#[test]
fn history_lists_each_change_and_follows_a_renamed_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["history", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = out.stdout;
    assert!(
        text.contains("REQ-AUTH-0001  oxispec/requirements/auth/session-timeout.md"),
        "{text}"
    );
    assert!(text.contains("rename the file"), "{text}");
    assert!(
        text.contains("moved: oxispec/requirements/auth/admin-session-timeout.md"),
        "{text}"
    );
    assert!(text.contains("accept the timeout requirement"), "{text}");
    assert!(
        text.contains("status: draft -> accepted; link added: decided-by ADR-0001"),
        "{text}"
    );
    assert!(
        text.contains("add the auth requirement and an adr"),
        "{text}"
    );
    assert!(text.contains("created"), "{text}");
    assert!(!text.contains("uncommitted"), "{text}");
    // Newest first.
    let newest = text.find("rename the file").unwrap();
    let oldest = text.find("add the auth requirement").unwrap();
    assert!(newest < oldest, "{text}");

    // An edit that is not committed shows at the top.
    let file = auth_path(p, "session-timeout");
    let current = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{current}\nAn extra paragraph.\n")).unwrap();
    let out = run(p, &["history", "REQ-AUTH-0001"]);
    let first_entry = out.stdout.lines().nth(1).unwrap();
    assert!(first_entry.contains("uncommitted"), "{}", out.stdout);
    assert!(out.stdout.contains("text changed"), "{}", out.stdout);
}

// verifies: REQ-HISTORY-0001.S2
#[test]
fn history_json_and_limit() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["history", "REQ-AUTH-0001", "--json"]);
    let report = json(&out);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["truncated"], false);
    let entries = report["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["event"], "changed");
    assert_eq!(entries[0]["changes"][0]["change"], "moved");
    assert_eq!(entries[2]["event"], "created");
    assert_eq!(
        entries[2]["commit"]["subject"],
        "add the auth requirement and an adr"
    );

    let out = run(p, &["history", "REQ-AUTH-0001", "--limit", "1", "--json"]);
    let report = json(&out);
    assert_eq!(report["entries"].as_array().unwrap().len(), 1);
    assert_eq!(report["truncated"], true);
    let human = run(p, &["history", "REQ-AUTH-0001", "--limit", "1"]);
    assert!(
        human.stdout.contains("more history exists"),
        "{}",
        human.stdout
    );
}

// verifies: REQ-HISTORY-0001.S3
#[test]
fn history_of_a_deleted_node_is_found_with_at() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    fs::remove_file(auth_path(p, "password-length")).unwrap();
    commit_all(p, "remove password length");

    let out = run(p, &["history", "REQ-AUTH-0002"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--at"), "{}", out.stderr);

    let out = run(p, &["history", "REQ-AUTH-0002", "--at", "HEAD~1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("add password length"), "{}", out.stdout);

    // The deletion itself shows when the history is read from the last commit.
    let out = run(p, &["history", "REQ-AUTH-0002", "--at", "HEAD"]);
    assert_eq!(out.code, 2, "the node does not exist at HEAD");
}

// verifies: REQ-REVISIONS-0001.S2
#[test]
fn show_and_check_can_look_at_an_older_revision() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    // Break something after the history above.
    let file = auth_path(p, "password-length");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-NOPE-0001\n",
        ),
    )
    .unwrap();
    commit_all(p, "link to something missing");

    let out = run(p, &["show", "REQ-AUTH-0001", "--at", "HEAD~4"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("[draft]"), "{}", out.stdout);
    assert!(
        out.stdout.contains("admin-session-timeout.md"),
        "{}",
        out.stdout
    );
    let out = run(p, &["show", "REQ-AUTH-0001"]);
    assert!(out.stdout.contains("[accepted]"), "{}", out.stdout);
    assert!(out.stdout.contains("session-timeout.md"), "{}", out.stdout);

    // The old revision was clean. The current one is not.
    let out = run(p, &["check", "--at", "HEAD~1"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.starts_with("checking "), "{}", out.stdout);
    assert_eq!(run(p, &["check"]).code, 1);

    let out = run(p, &["check", "--at", "HEAD~1", "--json"]);
    let report = json(&out);
    assert_eq!(report["at"]["subject"], "rename the file");
    assert!(report["at"]["commit"].as_str().unwrap().len() >= 40);
}

// verifies: REQ-DIFF-0002.S1
// verifies: REQ-DIFF-0002.S2
#[test]
fn diff_reports_nodes_and_findings() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["diff", "HEAD~3"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = out.stdout;
    assert!(text.contains("to the working tree"), "{text}");
    assert!(text.contains("+ REQ-AUTH-0002"), "{text}");
    assert!(text.contains("~ REQ-AUTH-0001"), "{text}");
    assert!(text.contains("status: draft -> accepted"), "{text}");
    assert!(text.contains("findings: 0 new, 0 fixed"), "{text}");

    // Two commits that introduce, then fix, a dangling link.
    let file = auth_path(p, "password-length");
    let original = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        original.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-NOPE-0001\n",
        ),
    )
    .unwrap();
    commit_all(p, "break a link");
    fs::write(&file, &original).unwrap();
    commit_all(p, "fix the link");

    let out = run(p, &["diff", "HEAD~2", "HEAD~1"]);
    assert!(
        out.stdout.contains("findings: 1 new, 0 fixed"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("new error[E002]"), "{}", out.stdout);
    let out = run(p, &["diff", "HEAD~1", "HEAD"]);
    assert!(
        out.stdout.contains("findings: 0 new, 1 fixed"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("fixed error[E002]"), "{}", out.stdout);
    let out = run(p, &["diff", "HEAD~2", "HEAD"]);
    assert!(
        out.stdout.contains("no changes to any node"),
        "{}",
        out.stdout
    );

    let out = run(p, &["diff", "HEAD~2", "HEAD~1", "--json"]);
    let report = json(&out);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["new_findings"].as_array().unwrap().len(), 1);
    assert_eq!(report["changed"][0]["id"], "REQ-AUTH-0002");
    assert_eq!(report["changed"][0]["changes"][0]["change"], "link_added");
}

// verifies: REQ-REVISIONS-0001.S1
#[test]
fn revisions_can_be_branches_tags_hashes_or_dates() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init"]).code, 0);
    run(p, &["new", "requirement", "auth", "Login"]);
    git_env(p, &["add", "-A"], &[]);
    git_env(
        p,
        &["commit", "-q", "-m", "first"],
        &[
            ("GIT_AUTHOR_DATE", "2026-01-10T12:00:00Z"),
            ("GIT_COMMITTER_DATE", "2026-01-10T12:00:00Z"),
        ],
    );
    git(p, &["tag", "specs-v1"]);
    let file = p.join("oxispec/requirements/auth/login.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("status: draft", "status: accepted")).unwrap();
    git_env(p, &["add", "-A"], &[]);
    git_env(
        p,
        &["commit", "-q", "-m", "second"],
        &[
            ("GIT_AUTHOR_DATE", "2026-02-20T12:00:00Z"),
            ("GIT_COMMITTER_DATE", "2026-02-20T12:00:00Z"),
        ],
    );

    let status_at = |rev: &str| -> String {
        let out = run(p, &["show", "REQ-AUTH-0001", "--at", rev]);
        assert_eq!(out.code, 0, "{rev}: {}{}", out.stdout, out.stderr);
        out.stdout
    };
    assert!(status_at("HEAD").contains("[accepted]"));
    assert!(status_at("HEAD~1").contains("[draft]"));
    assert!(status_at("specs-v1").contains("[draft]"));
    // A spec release tag works without its `specs-` prefix.
    assert!(status_at("v1").contains("[draft]"));
    assert!(status_at("date:2026-01-31").contains("[draft]"));
    assert!(status_at("date:2026-02-20").contains("[accepted]"));
    // Git cannot read dates after 2099, but any date up to then works.
    assert!(status_at("date:2099-12-31").contains("[accepted]"));

    for (rev, expected) in [
        ("date:2025-12-31", "no commit on or before"),
        ("date:yesterday", "date:2026-01-31"),
        ("no-such-rev", "unknown revision"),
    ] {
        let out = run(p, &["show", "REQ-AUTH-0001", "--at", rev]);
        assert_eq!(out.code, 2, "{rev}");
        assert!(out.stderr.contains(expected), "{rev}: {}", out.stderr);
    }
}

// verifies: REQ-HISTORY-0002.S1
#[test]
fn history_commands_need_a_git_repository_and_at_excludes_changed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    run(p, &["new", "requirement", "auth", "Login"]);
    for args in [
        &["history", "REQ-AUTH-0001"][..],
        &["diff", "HEAD"][..],
        &["show", "REQ-AUTH-0001", "--at", "HEAD"][..],
    ] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(
            out.stderr.contains("git repository"),
            "{args:?}: {}",
            out.stderr
        );
    }
    let out = run(p, &["check", "--at", "HEAD", "--changed"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("cannot be used with"), "{}", out.stderr);
}

// verifies: REQ-HISTORY-0002.S2
#[test]
fn history_in_a_repository_without_commits_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init"]).code, 0);
    run(p, &["new", "requirement", "auth", "Login"]);
    let out = run(p, &["history", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("created (not committed)"),
        "{}",
        out.stdout
    );
}

// ---- rollback and tag ----

fn head_subject(p: &Path) -> String {
    let out = Command::new("git")
        .args(["log", "-1", "--format=%s"])
        .current_dir(p)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git_status(p: &Path) -> String {
    let out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(p)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

// verifies: REQ-ROLLBACK-0004.S1
#[test]
fn rollback_restores_a_node_and_its_old_path_without_committing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    // Commit 1 is HEAD~3: the node was a draft, in its first file.
    let out = run(p, &["rollback", "HEAD~3", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("restore REQ-AUTH-0001"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("status: accepted -> draft"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("moved: "), "{}", out.stdout);

    assert!(auth_path(p, "admin-session-timeout").is_file());
    assert!(!auth_path(p, "session-timeout").exists());
    assert!(
        run(p, &["show", "REQ-AUTH-0001"])
            .stdout
            .contains("[draft]")
    );
    assert_eq!(run(p, &["check"]).code, 0);

    // Nothing was committed. The change waits for review.
    assert_eq!(head_subject(p), "rename the file");
    assert!(!git_status(p).is_empty());

    // Committing it is the new revision, and it shows in the history.
    commit_all(p, "roll the timeout back to a draft");
    let out = run(p, &["history", "REQ-AUTH-0001"]);
    let first = out.stdout.lines().nth(1).unwrap();
    assert!(
        first.contains("roll the timeout back to a draft"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("status: accepted -> draft"),
        "{}",
        out.stdout
    );
    // History is not rewritten: the older commits are all still there.
    assert!(
        out.stdout.contains("accept the timeout requirement"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-ROLLBACK-0004.S3
#[test]
fn rollback_dry_run_and_json_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["rollback", "HEAD~3", "REQ-AUTH-0001", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("dry run: nothing was changed"),
        "{}",
        out.stdout
    );
    assert!(git_status(p).is_empty());

    let out = run(
        p,
        &["rollback", "HEAD~3", "REQ-AUTH-0001", "--dry-run", "--json"],
    );
    let report = json(&out);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["dry_run"], true);
    assert_eq!(report["actions"][0]["action"], "restore");
    assert_eq!(report["actions"][0]["id"], "REQ-AUTH-0001");
    assert!(git_status(p).is_empty());
}

// verifies: REQ-ROLLBACK-0003.S1
#[test]
fn rollback_refuses_to_break_links_unless_forced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "refines", "REQ-AUTH-0002"]).code,
        0
    );
    commit_all(p, "link to the password requirement");

    // REQ-AUTH-0002 did not exist in the first commit, so this deletes it.
    let out = run(p, &["rollback", "HEAD~4", "REQ-AUTH-0002"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        out.stdout.contains("remove REQ-AUTH-0002"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("would break"), "{}", out.stdout);
    assert!(out.stderr.contains("new error"), "{}", out.stderr);
    assert!(
        auth_path(p, "password-length").is_file(),
        "nothing was touched"
    );
    assert!(git_status(p).is_empty());

    let out = run(p, &["rollback", "HEAD~4", "REQ-AUTH-0002", "--force"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(!auth_path(p, "password-length").exists());
    assert_eq!(
        run(p, &["check"]).code,
        1,
        "the link now dangles, as warned"
    );
}

// verifies: REQ-ROLLBACK-0003.S2
#[test]
fn rollback_refuses_to_lose_uncommitted_work_unless_forced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    let file = auth_path(p, "session-timeout");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}\nWork in progress.\n")).unwrap();

    let out = run(p, &["rollback", "HEAD~3", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("not committed"), "{}", out.stderr);
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("Work in progress.")
    );

    let out = run(p, &["rollback", "HEAD~3", "REQ-AUTH-0001", "--force"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(!file.exists());
}

// verifies: REQ-ROLLBACK-0004.S2
#[test]
fn rollback_recreates_deleted_nodes_and_all_restores_everything() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    fs::remove_file(auth_path(p, "password-length")).unwrap();
    commit_all(p, "delete the password requirement");

    let out = run(p, &["rollback", "HEAD~1", "REQ-AUTH-0002"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("recreate REQ-AUTH-0002"),
        "{}",
        out.stdout
    );
    assert!(auth_path(p, "password-length").is_file());
    commit_all(p, "bring it back");

    // Back to the very first commit: one node is restored, one is removed.
    let out = run(p, &["rollback", "HEAD~4", "--all"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["diff", "HEAD~4"]);
    assert!(
        out.stdout.contains("no changes to any node"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-ROLLBACK-0004.S4
#[test]
fn rollback_explains_bad_input() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    let cases: [(&[&str], &str); 5] = [
        (&["rollback", "HEAD~1"], "name the nodes"),
        (
            &["rollback", "HEAD~1", "REQ-AUTH-0001", "--all"],
            "not both",
        ),
        (
            &["rollback", "HEAD~1", "REQ-NOPE-0001"],
            "no node REQ-NOPE-0001",
        ),
        (
            &["rollback", "no-such-rev", "REQ-AUTH-0001"],
            "unknown revision",
        ),
        (
            &[
                "rollback",
                "HEAD~1",
                "REQ-AUTH-0001",
                "--dry-run",
                "--force",
                "--all",
            ],
            "not both",
        ),
    ];
    for (args, expected) in cases {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains(expected), "{args:?}: {}", out.stderr);
    }
    assert!(git_status(p).is_empty());

    let plain = tempfile::tempdir().unwrap();
    assert_eq!(run(plain.path(), &["init"]).code, 0);
    let out = run(plain.path(), &["rollback", "HEAD", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("git repository"), "{}", out.stderr);
}

// verifies: REQ-TAGS-0001.S1
#[test]
fn tags_name_revisions_and_work_with_at() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["tag"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("no spec tags yet"), "{}", out.stdout);

    // Tag the first commit, then the latest one.
    let out = run(p, &["tag", "v1", "--at", "HEAD~3", "-m", "first draft"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("as specs-v1"), "{}", out.stdout);
    assert_eq!(run(p, &["tag", "v2"]).code, 0);

    let out = run(p, &["tag"]);
    assert!(out.stdout.contains("v1"), "{}", out.stdout);
    assert!(out.stdout.contains("first draft"), "{}", out.stdout);
    assert!(out.stdout.contains("v2"), "{}", out.stdout);
    let tags = json(&run(p, &["tag", "--json"]));
    assert_eq!(tags["schema_version"], 1);
    assert_eq!(tags["tags"].as_array().unwrap().len(), 2);

    // The tag is a revision for every history command.
    assert!(
        run(p, &["show", "REQ-AUTH-0001", "--at", "v1"])
            .stdout
            .contains("[draft]")
    );
    assert!(
        run(p, &["show", "REQ-AUTH-0001", "--at", "v2"])
            .stdout
            .contains("[accepted]")
    );
    let out = run(p, &["diff", "v1", "v2"]);
    assert!(out.stdout.contains("+ REQ-AUTH-0002"), "{}", out.stdout);
    assert_eq!(
        run(p, &["rollback", "v1", "REQ-AUTH-0001", "--dry-run"]).code,
        0
    );

    // Tags are never moved, and names must be valid.
    let out = run(p, &["tag", "v1"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("already exists"), "{}", out.stderr);
    let out = run(p, &["tag", "bad name"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("not a valid tag name"),
        "{}",
        out.stderr
    );
    let out = run(p, &["tag", "--at", "HEAD"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("give it a name"), "{}", out.stderr);
}

// verifies: REQ-TAGS-0001.S2
#[test]
fn a_tag_says_when_spec_changes_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    let file = auth_path(p, "session-timeout");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}\nNot committed.\n")).unwrap();

    let out = run(p, &["tag", "v1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("1 spec file(s) have changes that are not committed"),
        "{}",
        out.stdout
    );
    let out = run(p, &["tag", "v0", "--at", "HEAD~1"]);
    assert!(!out.stdout.contains("not committed"), "{}", out.stdout);
}

// ---- change sets ----

fn change_file(p: &Path) -> std::path::PathBuf {
    p.join("oxispec/changes/0001-tighten-timeouts.md")
}

fn project_with_a_change_set(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    assert_eq!(
        run(p, &["new", "requirement", "auth", "Admin session timeout"]).code,
        0
    );
    let out = run(p, &["new", "change", "Tighten timeouts"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("CHG-0001"), "{}", out.stdout);
    assert!(change_file(p).is_file());
    assert_eq!(
        run(p, &["link", "CHG-0001", "changes", "REQ-AUTH-0001"]).code,
        0
    );
}

// verifies: REQ-CHANGE-0001.S1
#[test]
fn a_change_set_moves_through_its_lifecycle_and_records_the_approval() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_change_set(p);
    assert_eq!(run(p, &["check"]).code, 0);

    let out = run(p, &["change", "list"]);
    assert!(out.stdout.contains("CHG-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("draft"), "{}", out.stdout);
    assert!(out.stdout.contains("Tighten timeouts"), "{}", out.stdout);

    // Steps cannot be skipped.
    let out = run(p, &["change", "status", "CHG-0001", "approved"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("in-review"), "{}", out.stderr);
    assert!(out.stderr.contains("--force"), "{}", out.stderr);

    assert_eq!(
        run(p, &["change", "status", "CHG-0001", "in-review"]).code,
        0
    );
    let out = run(
        p,
        &[
            "change", "status", "CHG-0001", "approved", "--by", "Ann Lee",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("approved by Ann Lee on 20"),
        "{}",
        out.stdout
    );
    let text = fs::read_to_string(change_file(p)).unwrap();
    assert!(text.contains("status: approved"), "{text}");
    assert!(text.contains("approved_by: \"Ann Lee\""), "{text}");
    assert!(text.contains("approved_on: \"20"), "{text}");
    assert!(
        text.contains("links:\n  changes:\n    - REQ-AUTH-0001\n"),
        "{text}"
    );
    assert!(text.contains("# CHG-0001: Tighten timeouts"), "{text}");
    assert_eq!(run(p, &["check"]).code, 0);

    // Merging keeps who approved it.
    assert_eq!(run(p, &["change", "status", "CHG-0001", "merged"]).code, 0);
    let out = run(p, &["change", "list", "--status", "merged"]);
    assert!(out.stdout.contains("approved by Ann Lee"), "{}", out.stdout);
    let out = run(p, &["change", "list", "--status", "draft"]);
    assert!(
        out.stdout.contains("no change sets that are draft"),
        "{}",
        out.stdout
    );

    // A merged change set can be reverted, and nothing else comes after that.
    assert_eq!(
        run(p, &["change", "status", "CHG-0001", "reverted"]).code,
        0
    );
    let out = run(p, &["change", "status", "CHG-0001", "draft"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--force"), "{}", out.stderr);
    let out = run(p, &["change", "status", "CHG-0001", "draft", "--force"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("withdrawn"), "{}", out.stdout);
    let text = fs::read_to_string(change_file(p)).unwrap();
    assert!(
        !text.contains("approved_by") && !text.contains("approved_on"),
        "{text}"
    );

    let out = run(p, &["change", "status", "CHG-0001", "draft"]);
    assert!(out.stdout.contains("already draft"), "{}", out.stdout);
}

// verifies: REQ-CHANGE-0002.S1
#[test]
fn approving_needs_a_name_from_git_or_from_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_change_set(p);
    assert_eq!(
        run(p, &["change", "status", "CHG-0001", "in-review"]).code,
        0
    );

    // A git configuration with no user name at all.
    let empty = p.join("empty-gitconfig");
    fs::write(&empty, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(["change", "status", "CHG-0001", "approved"])
        .current_dir(p)
        .env("GIT_CONFIG_GLOBAL", &empty)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--by NAME"), "{stderr}");
    assert!(
        !fs::read_to_string(change_file(p))
            .unwrap()
            .contains("approved")
    );
}

// verifies: REQ-CHANGE-0003.S1
#[test]
fn hand_edited_change_sets_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_change_set(p);
    let file = change_file(p);
    let original = fs::read_to_string(&file).unwrap();

    fs::write(&file, original.replace("status: draft", "status: approved")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("E013"), "{}", out.stdout);

    fs::write(&file, original.replace("status: draft", "status: finished")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("E012"), "{}", out.stdout);
}

// verifies: REQ-CHANGE-0001.S2
#[test]
fn change_commands_refuse_nodes_and_statuses_that_do_not_fit() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_change_set(p);
    let cases: [(&[&str], &str); 4] = [
        (
            &["change", "status", "REQ-AUTH-0001", "approved"],
            "not a change set",
        ),
        (&["change", "status", "CHG-9999", "approved"], "no node"),
        (
            &["change", "status", "CHG-0001", "finished"],
            "unknown status",
        ),
        (
            &["change", "list", "--status", "finished"],
            "unknown status",
        ),
    ];
    for (args, expected) in cases {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains(expected), "{args:?}: {}", out.stderr);
    }
}

// verifies: REQ-CHANGE-0004.S1
#[test]
fn change_list_json_has_what_a_release_needs() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_change_set(p);
    run(p, &["change", "status", "CHG-0001", "in-review"]);
    run(
        p,
        &[
            "change", "status", "CHG-0001", "approved", "--by", "Ann Lee",
        ],
    );

    let report = json(&run(p, &["change", "list", "--json"]));
    assert_eq!(report["schema_version"], 1);
    let first = &report["change_sets"][0];
    assert_eq!(first["id"], "CHG-0001");
    assert_eq!(first["status"], "approved");
    assert_eq!(first["title"], "Tighten timeouts");
    assert_eq!(first["approved_by"], "Ann Lee");
    assert_eq!(first["changes"][0], "REQ-AUTH-0001");
}

fn release_project(p: &Path) {
    git(p, &["init", "-q"]);
    let out = run(p, &["init", "--preset", "standard", "--with", "releases"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    run(p, &["new", "requirement", "auth", "Admin session timeout"]);
    commit_all(p, "first requirement");
}

fn release_tags(p: &Path) -> String {
    let out = Command::new("git")
        .args(["tag", "--list", "specs-v*"])
        .current_dir(p)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

// verifies: REQ-RELEASE-0002.S4
#[test]
fn a_first_release_is_prepared_checked_and_published() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    release_project(p);

    let out = run(p, &["release", "prepare", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["version"], "0.1.0");
    assert_eq!(v["base"], serde_json::Value::Null);
    assert_eq!(v["id"], "REL-0001");
    let manifest = p.join("oxispec/releases/0.1.0.md");
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("type: release") && text.contains("version: \"0.1.0\""));
    assert!(text.contains("The first release."), "{text}");
    assert!(text.contains("requirement REQ-AUTH-0001: Admin session timeout"));

    // A second prepare for the same version does not overwrite the notes.
    let again = run(p, &["release", "prepare", "0.1.0"]);
    assert_eq!(again.code, 2);
    assert!(again.stderr.contains("--force"), "{}", again.stderr);

    // The manifest has to be committed before publishing.
    let out = run(p, &["release", "publish", "0.1.0"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("not committed"), "{}", out.stderr);
    assert_eq!(release_tags(p), "");

    let out = run(p, &["release", "check", "0.1.0"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("ready to publish"));
    commit_all(p, "prepare release 0.1.0");

    let out = run(p, &["release", "publish", "0.1.0"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("specs-v0.1.0"));
    assert_eq!(release_tags(p).trim(), "specs-v0.1.0");

    // It is released once, and the tag works with --at.
    let out = run(p, &["release", "publish", "0.1.0"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("already released"), "{}", out.stdout);
    let out = run(p, &["show", "REQ-AUTH-0001", "--at", "v0.1.0"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    let out = run(p, &["release", "list", "--json"]);
    let v = json(&out);
    assert_eq!(v["releases"][0]["version"], "0.1.0");
    assert_eq!(v["releases"][0]["state"], "released");
    assert_eq!(v["releases"][0]["tag"], "specs-v0.1.0");

    // Nothing changed since, so there is nothing to release.
    let out = run(p, &["release", "prepare"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("nothing has changed"), "{}", out.stderr);
}

// verifies: REQ-RELEASE-0002.S2
#[test]
fn a_release_waits_for_its_change_sets_to_be_approved() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    release_project(p);
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 0);
    commit_all(p, "release 0.1.0");
    assert_eq!(run(p, &["release", "publish", "0.1.0"]).code, 0);

    // A new requirement, with a change set that is still a draft.
    run(p, &["new", "requirement", "auth", "Password length"]);
    run(p, &["new", "change", "Add a password rule"]);
    run(p, &["link", "CHG-0001", "changes", "REQ-AUTH-0002"]);
    let out = run(p, &["release", "prepare", "--json"]);
    let v = json(&out);
    assert_eq!(v["version"], "0.2.0", "{}", out.stdout);
    assert_eq!(v["base"], "0.1.0");
    assert_eq!(v["bump"], "minor");
    assert_eq!(v["change_sets"][0]["id"], "CHG-0001");
    let text = fs::read_to_string(p.join("oxispec/releases/0.2.0.md")).unwrap();
    assert!(text.contains("includes: [CHG-0001]"), "{text}");
    assert!(text.contains("## Added") && text.contains("## Change sets"));
    commit_all(p, "prepare 0.2.0");

    let out = run(p, &["release", "check", "0.2.0"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("not approved yet: CHG-0001"),
        "{}",
        out.stdout
    );
    let out = run(p, &["release", "publish", "0.2.0"]);
    assert_eq!(out.code, 1);
    assert_eq!(release_tags(p).trim(), "specs-v0.1.0");

    run(p, &["change", "status", "CHG-0001", "in-review"]);
    run(
        p,
        &[
            "change", "status", "CHG-0001", "approved", "--by", "Ann Lee",
        ],
    );
    commit_all(p, "approve the change set");
    let out = run(p, &["release", "check", "0.2.0", "--json"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(json(&out)["can_release"], true);
    assert_eq!(run(p, &["release", "publish", "0.2.0"]).code, 0);
    assert!(release_tags(p).contains("specs-v0.2.0"));
}

// verifies: REQ-RELEASE-0001.S1
// verifies: REQ-RELEASE-0001.S3
#[test]
fn removing_a_requirement_is_breaking_and_a_low_version_only_warns() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    release_project(p);
    run(p, &["new", "requirement", "auth", "Password length"]);
    commit_all(p, "second requirement");
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 0);
    commit_all(p, "release 0.1.0");
    assert_eq!(run(p, &["release", "publish", "0.1.0"]).code, 0);

    fs::remove_file(auth_path(p, "password-length")).unwrap();
    let out = run(p, &["release", "prepare", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("suggested version: 0.2.0"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("## Breaking"), "{}", out.stdout);
    assert!(out.stdout.contains("removed requirement REQ-AUTH-0002"));
    assert!(!p.join("oxispec/releases/0.2.0.md").exists());

    // A patch version for a breaking change is allowed, with a warning.
    let out = run(p, &["release", "prepare", "0.1.1"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("warning: the changes suggest 0.2.0"),
        "{}",
        out.stdout
    );
    commit_all(p, "prepare 0.1.1");
    let out = run(p, &["release", "check", "0.1.1"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("warn "), "{}", out.stdout);

    // Versions have to look like versions, and go up.
    assert_eq!(run(p, &["release", "check", "one"]).code, 2);
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 2);
}

// verifies: REQ-RELEASE-0004.S1
#[test]
fn releases_need_the_module_and_a_repository() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    let out = run(p, &["release", "list"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("modules add releases"),
        "{}",
        out.stderr
    );
    assert_eq!(run(p, &["modules", "add", "releases"]).code, 0);
    let out = run(p, &["release", "list"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("no releases yet"));

    let plain = tempfile::tempdir().unwrap();
    assert_eq!(
        run(
            plain.path(),
            &["init", "--preset", "minimal", "--with", "releases"]
        )
        .code,
        0
    );
    let out = run(plain.path(), &["release", "list"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("git repository"), "{}", out.stderr);
}

/// `main` has one good requirement and one that links to a node that does not
/// exist, an old problem. A branch `feature` starts from there.
fn ci_project(p: &Path) {
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    run(p, &["new", "requirement", "auth", "Good"]);
    run(p, &["new", "requirement", "auth", "Old problem"]);
    run(p, &["link", "REQ-AUTH-0002", "refines", "REQ-AUTH-0001"]);
    let file = auth_path(p, "old-problem");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("REQ-AUTH-0001", "REQ-NOPE-0001")).unwrap();
    commit_all(p, "main with an old error");
    git(p, &["checkout", "-q", "-b", "feature"]);
}

// verifies: REQ-CI-0001.S1
#[test]
fn ci_reports_only_what_the_change_introduced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    ci_project(p);
    assert_eq!(run(p, &["check"]).code, 1, "the old error is there");

    // A clean change passes, although `check` still fails on the old error.
    run(p, &["new", "requirement", "auth", "Clean"]);
    let out = run(p, &["ci", "--base", "main"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("0 new errors"), "{}", out.stdout);
    assert!(
        out.stdout.contains("1 existing not shown"),
        "{}",
        out.stdout
    );

    // A change that adds an error fails, and only that error is reported.
    run(p, &["new", "requirement", "auth", "Broken"]);
    let broken = auth_path(p, "broken");
    let text = fs::read_to_string(&broken).unwrap();
    fs::write(
        &broken,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-GONE-0001\n",
        ),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["errors"], 1);
    assert_eq!(v["failed"], true);
    assert_eq!(v["existing_findings"], 1);
    assert_eq!(v["new_findings"][0]["id"], "REQ-AUTH-0004");
    assert_eq!(v["bump"], "minor");
    assert!(
        v["new_findings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("REQ-GONE-0001"),
        "{v}"
    );
}

// verifies: REQ-CI-0002.S1
#[test]
fn ci_writes_sarif_junit_and_a_pull_request_comment() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    ci_project(p);
    run(p, &["new", "requirement", "auth", "Broken"]);
    let broken = auth_path(p, "broken");
    let text = fs::read_to_string(&broken).unwrap();
    fs::write(
        &broken,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  refines: REQ-GONE-0001\n",
        ),
    )
    .unwrap();

    let out = run(
        p,
        &[
            "ci",
            "--base",
            "main",
            "--sarif",
            "out/oxispec.sarif",
            "--junit",
            "out/junit.xml",
            "--markdown",
            "out/comment.md",
        ],
    );
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);

    let sarif: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(p.join("out/oxispec.sarif")).unwrap()).unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "E002");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "oxispec/requirements/auth/broken.md"
    );

    let junit = fs::read_to_string(p.join("out/junit.xml")).unwrap();
    assert!(junit.contains("<testsuite name=\"oxispec ci\""), "{junit}");
    assert!(junit.contains("name=\"REQ-AUTH-0003\""), "{junit}");
    assert!(junit.contains("<failure"), "{junit}");

    let comment = fs::read_to_string(p.join("out/comment.md")).unwrap();
    assert!(comment.starts_with("<!-- oxispec-ci -->"), "{comment}");
    assert!(
        comment.contains("❌ New findings: **1 error**"),
        "{comment}"
    );
    assert!(
        comment.contains("oxispec/requirements/auth/broken.md"),
        "{comment}"
    );
}

// verifies: REQ-CI-0001.S2
#[test]
fn ci_warnings_fail_only_with_strict() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    ci_project(p);
    run(p, &["new", "requirement", "auth", "Odd link"]);
    let file = auth_path(p, "odd-link");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: draft\n",
            "status: draft\nlinks:\n  wibble: REQ-AUTH-0001\n",
        ),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "main"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("1 new warnings"), "{}", out.stdout);
    assert_eq!(run(p, &["ci", "--base", "main", "--strict"]).code, 1);
}

// verifies: REQ-CI-0003.S1
#[test]
fn ci_compares_with_where_the_branch_started_not_with_newer_work_on_the_base() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    ci_project(p);
    run(p, &["new", "requirement", "auth", "On the branch"]);
    commit_all(p, "branch work");

    // `main` moves on while the branch is open.
    git(p, &["checkout", "-q", "main"]);
    run(p, &["new", "requirement", "billing", "Only on main"]);
    commit_all(p, "main moves on");
    git(p, &["checkout", "-q", "feature"]);

    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["removed"].as_array().unwrap().len(), 0, "{v}");
    // Only the branch's own requirement is new, even though it is committed.
    let added = v["added"].as_array().unwrap();
    assert_eq!(added.len(), 1, "{v}");
    assert_eq!(added[0]["id"], "REQ-AUTH-0003");
}

// verifies: REQ-CI-0003.S2
#[test]
fn ci_explains_a_missing_base() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    ci_project(p);
    let out = run(p, &["ci"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("origin/main"), "{}", out.stderr);
    assert!(out.stderr.contains("fetch-depth"), "{}", out.stderr);
    let plain = tempfile::tempdir().unwrap();
    assert_eq!(run(plain.path(), &["init", "--preset", "minimal"]).code, 0);
    let out = run(plain.path(), &["ci"]);
    assert_eq!(out.code, 2);
}

// verifies: REQ-SEARCH-0001.S1
// verifies: REQ-SEARCH-0002.S1
#[test]
fn search_finds_nodes_and_keeps_its_index_up_to_date() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    fs::write(
        auth_path(p, "admin-session-timeout"),
        "---\nid: REQ-AUTH-0001\ntype: requirement\nstatus: draft\n---\n### Requirement: Admin session timeout\nThe system SHALL end an idle administrator session.\n\n#### Scenario: Idle {#S1}\n- **WHEN** idle\n- **THEN** ended\n",
    )
    .unwrap();

    let out = run(p, &["search", "idle", "administrators", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["hits"][0]["id"], "REQ-AUTH-0001");
    assert!(
        v["hits"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("**idle**"),
        "{v}"
    );
    assert_eq!(v["index"]["added"], 3);
    assert!(p.join(".oxispec/cache/search/manifest.json").is_file());

    // The second search reads nothing again, and an edit is picked up.
    let v = json(&run(p, &["search", "idle", "--json"]));
    assert_eq!(v["index"]["unchanged"], 3);
    let text = fs::read_to_string(auth_path(p, "admin-session-timeout")).unwrap();
    fs::write(
        auth_path(p, "admin-session-timeout"),
        text.replace("idle administrator", "inactive operator")
            .replace("Idle", "Quiet")
            .replace("idle", "quiet"),
    )
    .unwrap();
    let out = run(p, &["search", "idle"]);
    assert!(out.stdout.contains("no matches"), "{}", out.stdout);
    assert!(out.stderr.contains("1 changed"), "{}", out.stderr);
    let out = run(p, &["search", "inactive", "--type", "requirement"]);
    assert!(out.stdout.contains("REQ-AUTH-0001"), "{}", out.stdout);
    let out = run(p, &["search", "inactive", "--type", "adr"]);
    assert!(out.stdout.contains("no matches"), "{}", out.stdout);
    assert_eq!(run(p, &["search", "inactive", "--rebuild"]).code, 0);
}

// verifies: REQ-SEARCH-0001.S5
#[test]
fn search_marks_a_node_with_some_of_the_words_as_partial() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let v = json(&run(p, &["search", "postgres", "unicorns", "--json"]));
    let hits = v["hits"].as_array().unwrap();
    assert!(!hits.is_empty(), "{v}");
    assert!(hits.iter().all(|h| h["partial"] == true), "{v}");
    // A node with every word has no `partial` key at all.
    let v = json(&run(p, &["search", "postgres", "--json"]));
    assert!(v["hits"][0].get("partial").is_none(), "{v}");
    let out = run(p, &["search", "postgres", "unicorns"]);
    assert!(out.stdout.contains("[partial]"), "{}", out.stdout);
    let out = run(p, &["search", "postgres"]);
    assert!(!out.stdout.contains("[partial]"), "{}", out.stdout);
    let out = run(p, &["search", "unicorns", "dragons"]);
    assert!(out.stdout.contains("no matches"), "{}", out.stdout);
}

// verifies: REQ-INDEX-0001.S3
#[test]
fn search_without_a_cache_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let _ = fs::remove_dir_all(p.join(".oxispec/cache"));
    let out = run(p, &["--no-cache", "search", "postgres"]);
    assert_eq!(out.code, 0, "{}{}", out.stderr, out.stdout);
    assert!(out.stdout.contains("ADR-0001"), "{}", out.stdout);
    assert!(!p.join(".oxispec/cache").exists());
    assert_eq!(run(p, &["search", "   "]).code, 2);
}

// verifies: REQ-SITE-0001.S1, REQ-SITE-0001.S2
#[test]
fn site_builds_a_page_per_node_linked_by_id() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]);

    let out = run(p, &["site", "--out", "public", "--title", "Demo"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("wrote 4 pages"), "{}", out.stdout);
    let site = p.join("public");
    for page in [
        "index.html",
        "REQ-AUTH-0001.html",
        "REQ-AUTH-0002.html",
        "ADR-0001.html",
        "style.css",
    ] {
        assert!(site.join(page).is_file(), "{page}");
    }
    let req = fs::read_to_string(site.join("REQ-AUTH-0001.html")).unwrap();
    assert!(
        req.contains("<a href=\"ADR-0001.html\">ADR-0001</a>"),
        "{req}"
    );
    assert!(req.contains("id=\"S1\""), "scenario anchors: {req}");
    assert!(
        req.contains("<title>REQ-AUTH-0001 Admin session timeout · Demo</title>"),
        "{req}"
    );
    let adr = fs::read_to_string(site.join("ADR-0001.html")).unwrap();
    assert!(adr.contains("What links here"), "{adr}");
    assert!(adr.contains("href=\"REQ-AUTH-0001.html\""), "{adr}");

    // A rebuild removes the page of a node that is gone, and keeps other files.
    fs::write(site.join("CNAME"), "example.com").unwrap();
    fs::remove_file(auth_path(p, "password-length")).unwrap();
    assert_eq!(run(p, &["site", "--out", "public"]).code, 0);
    assert!(!site.join("REQ-AUTH-0002.html").exists());
    assert!(site.join("CNAME").is_file());

    // The output folder must not be the project itself.
    let out = run(p, &["site", "--out", "."]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("folder of its own"), "{}", out.stderr);
}

// verifies: REQ-SITE-0002.S1
#[test]
fn site_at_a_revision_shows_the_specs_as_they_were() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    git(p, &["tag", "-a", "-m", "first", "specs-first", "HEAD~3"]);

    assert_eq!(run(p, &["site", "--out", "old", "--at", "first"]).code, 0);
    assert_eq!(run(p, &["site", "--out", "new"]).code, 0);
    let old = fs::read_to_string(p.join("old/index.html")).unwrap();
    let new = fs::read_to_string(p.join("new/index.html")).unwrap();
    assert!(old.contains("2 nodes"), "{old}");
    assert!(new.contains("3 nodes"), "{new}");
    assert!(!p.join("old/REQ-AUTH-0002.html").exists());
    assert!(p.join("new/REQ-AUTH-0002.html").exists());
    let page = fs::read_to_string(p.join("old/REQ-AUTH-0001.html")).unwrap();
    assert!(page.contains("<article>"), "text comes from git: {page}");
    assert!(page.contains("status-draft"), "{page}");
}

// verifies: REQ-SITE-0003.S1
#[test]
fn site_releases_builds_every_version_with_a_picker_and_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    run(p, &["new", "requirement", "auth", "Admin session timeout"]);
    commit_all(p, "first");
    assert_eq!(run(p, &["tag", "v1"]).code, 0);
    run(p, &["new", "requirement", "auth", "Password length"]);
    commit_all(p, "second");
    assert_eq!(run(p, &["tag", "v2"]).code, 0);
    run(p, &["new", "adr", "Use Postgres"]);

    let out = run(p, &["site", "--out", "public", "--releases"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("3 versions"), "{}", out.stdout);
    let site = p.join("public");
    for version in ["latest", "v1", "v2"] {
        assert!(site.join(version).join("index.html").is_file(), "{version}");
        assert!(site.join(version).join("style.css").is_file(), "{version}");
    }
    assert!(!site.join("v1/REQ-AUTH-0002.html").exists());
    assert!(site.join("v2/REQ-AUTH-0002.html").is_file());
    assert!(site.join("latest/ADR-0001.html").is_file());
    assert!(!site.join("v2/ADR-0001.html").exists());

    let root = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(root.contains("url=latest/index.html"), "{root}");
    assert!(
        root.contains("v1/index.html") && root.contains("v2/index.html"),
        "{root}"
    );

    let page = fs::read_to_string(site.join("v2/REQ-AUTH-0002.html")).unwrap();
    assert!(
        page.contains("<option value=\"v2\" selected>v2</option>"),
        "{page}"
    );
    assert!(page.contains("<option value=\"v1\">v1</option>"), "{page}");
    assert!(
        page.contains("Since v1") && page.contains("new in this version"),
        "{page}"
    );
    let first = fs::read_to_string(site.join("v1/REQ-AUTH-0001.html")).unwrap();
    assert!(
        !first.contains("Since"),
        "the oldest version has nothing to compare with: {first}"
    );
    let latest = fs::read_to_string(site.join("latest/ADR-0001.html")).unwrap();
    assert!(latest.contains("Since v2"), "{latest}");

    // The two ways of choosing a version do not mix.
    assert_eq!(run(p, &["site", "--releases", "--at", "v1"]).code, 2);
}

fn trace_project(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    run(p, &["new", "requirement", "auth", "Admin session timeout"]);
    let file = auth_path(p, "admin-session-timeout");
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str("\n#### Scenario: Active admin {#S2}\n- **WHEN** active\n- **THEN** open\n");
    fs::write(&file, text).unwrap();
    fs::create_dir_all(p.join("src")).unwrap();
    fs::create_dir_all(p.join("tests")).unwrap();
    fs::write(
        p.join("src/auth.rs"),
        "fn other() {}\n\n/// spec: REQ-AUTH-0001\nfn expire_admin_session() {}\n",
    )
    .unwrap();
    fs::write(
        p.join("tests/auth.rs"),
        "// verifies: REQ-AUTH-0001.S1\n#[test]\nfn idle() {}\n",
    )
    .unwrap();
}

// verifies: REQ-TRACE-0002.S1
#[test]
fn coverage_and_trace_follow_spec_and_verifies_comments() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);

    let out = run(p, &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("requirements: 1 implemented of 1 (100%)"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("scenarios:    1 verified of 2 (50%)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("REQ-AUTH-0001.S2"), "{}", out.stdout);

    let v = json(&run(p, &["coverage", "--json"]));
    assert_eq!(v["unverified"][0], "REQ-AUTH-0001.S2");
    assert_eq!(v["verified_percent"], 50.0);
    assert_eq!(v["annotations"], 2);

    // A threshold turns the report into a gate.
    assert_eq!(run(p, &["coverage", "--fail-under", "50"]).code, 0);
    let out = run(p, &["coverage", "--fail-under", "100"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("below the --fail-under"),
        "{}",
        out.stdout
    );

    let out = run(p, &["trace", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("src/auth.rs:3"), "{}", out.stdout);
    assert!(out.stdout.contains("S1"), "{}", out.stdout);
    assert!(
        out.stdout.contains("verified by tests/auth.rs:1"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("Active admin: NOT VERIFIED"),
        "{}",
        out.stdout
    );
    let v = json(&run(p, &["trace", "REQ-AUTH-0001", "--json"]));
    assert_eq!(v["implemented_by"][0]["path"], "src/auth.rs");
    assert_eq!(
        v["scenarios"][1]["verified_by"].as_array().unwrap().len(),
        0
    );

    let out = run(p, &["trace"]);
    assert!(
        out.stdout.contains("2 annotations in 2 files"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["trace", "REQ-NOPE-0001"]).code, 2);

    // A test-case node's link counts as well.
    run(p, &["new", "requirement", "auth", "Other"]);
    let out = run(p, &["coverage", "--status", "accepted"]);
    assert!(out.stdout.contains("requirements: n/a"), "{}", out.stdout);
}

// verifies: REQ-TRACE-0002.S4
#[test]
fn coverage_says_when_no_requirement_has_the_status() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    let out = run(p, &["coverage", "--status", "nonesuch"]);
    assert!(
        out.stderr
            .contains("nothing that coverage counts has the status `nonesuch`"),
        "{}",
        out.stderr
    );
    let out = run(p, &["coverage", "--status", "DRAFT"]);
    assert!(!out.stderr.contains("has the status"), "{}", out.stderr);
}

// verifies: REQ-TRACE-0002.S2
#[test]
fn coverage_reports_annotations_that_point_at_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    fs::write(
        p.join("src/more.rs"),
        "// spec: REQ-NOPE-0001\n// verifies: REQ-AUTH-0001.S9\n",
    )
    .unwrap();
    let out = run(p, &["coverage", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    let findings = v["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{v}");
    assert_eq!(findings[0]["code"], "E014");
    assert_eq!(findings[0]["path"], "src/more.rs");
    assert_eq!(findings[0]["line"], 1);
    assert_eq!(findings[1]["code"], "E015");
    let out = run(p, &["coverage"]);
    assert!(out.stdout.contains("error[E014]"), "{}", out.stdout);
    assert!(out.stdout.contains("--> src/more.rs:1"), "{}", out.stdout);
}

// verifies: REQ-TRACE-0007.S1
#[test]
fn trace_finds_a_test_by_the_id_in_its_title_when_the_project_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("specs/test-cases")).unwrap();
    fs::write(
        p.join("specs/test-cases/TC-CAT-001.md"),
        "---\nid: TC-CAT-001\ntype: test-case\ntitle: Catalog is anonymous\n---\n# TC-CAT-001\n",
    )
    .unwrap();
    fs::write(
        p.join("a.test.ts"),
        "it('TC-CAT-001 lists programs', () => {});\nit('TC-CAT-002 has no node', () => {});\n",
    )
    .unwrap();
    let out = run(p, &["trace", "TC-CAT-001"]);
    assert!(!out.stdout.contains("a.test.ts"), "{}", out.stdout);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("trace:\n  test_ids: ['TC-[A-Z]+-[0-9]+']\n");
    fs::write(&config, text).unwrap();
    let out = run(p, &["trace", "TC-CAT-001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("verified by:"), "{}", out.stdout);
    assert!(out.stdout.contains("a.test.ts:1"), "{}", out.stdout);
    // A title that names no node is not an error.
    let out = run(p, &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(!out.stdout.contains("E014"), "{}", out.stdout);
}

// verifies: REQ-TRACE-0005.S1
#[test]
fn trace_leaves_out_excluded_paths_markdown_and_ignored_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    fs::create_dir_all(p.join("vendor")).unwrap();
    fs::create_dir_all(p.join("build")).unwrap();
    fs::write(p.join("vendor/lib.rs"), "// spec: REQ-NOPE-0001\n").unwrap();
    fs::write(p.join("build/gen.rs"), "// spec: REQ-NOPE-0002\n").unwrap();
    fs::write(p.join("NOTES.md"), "// spec: REQ-NOPE-0003\n").unwrap();
    fs::write(p.join(".gitignore"), "build/\n").unwrap();
    assert_eq!(
        run(p, &["coverage"]).code,
        1,
        "vendor is scanned until excluded"
    );

    let config = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{config}trace:\n  exclude: [\"vendor/**\"]\n"),
    )
    .unwrap();
    let out = run(p, &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("2 annotations in"), "{}", out.stdout);
}

// verifies: REQ-MODULES-0001.S1
#[test]
fn trace_needs_the_tests_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    for command in ["trace", "coverage"] {
        let out = run(p, &[command]);
        assert_eq!(out.code, 2);
        assert!(out.stderr.contains("modules add tests"), "{}", out.stderr);
    }
}

// verifies: REQ-SUSPECT-0001.S2
#[test]
fn links_go_suspect_when_the_code_or_the_spec_changes_until_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    fs::write(
        p.join("src/auth.rs"),
        "// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(15);\n}\n",
    )
    .unwrap();

    // Nothing is confirmed yet: reported, not failed, unless asked.
    let out = run(p, &["suspect"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("2 ok") || out.stdout.contains("0 ok, 0 suspect, 2 unconfirmed"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["suspect", "--strict"]).code, 1);
    assert_eq!(
        run(p, &["confirm"]).code,
        2,
        "confirming needs ids or --all"
    );
    assert_eq!(run(p, &["confirm", "REQ-NOPE-0001"]).code, 2);

    let out = run(p, &["confirm", "--all", "--dry-run"]);
    assert!(out.stdout.contains("would confirm 2"), "{}", out.stdout);
    assert!(!p.join(".oxispec/trace.lock.json").exists());
    let out = run(p, &["confirm", "--all"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("confirmed 2 link(s)"), "{}", out.stdout);
    let lock = fs::read_to_string(p.join(".oxispec/trace.lock.json")).unwrap();
    assert!(
        lock.contains("spec REQ-AUTH-0001 src/auth.rs expire_admin_session"),
        "{lock}"
    );
    let out = run(p, &["suspect", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("2 ok, 0 suspect"), "{}", out.stdout);

    // Formatting and comments are not a change.
    fs::write(
        p.join("src/auth.rs"),
        concat!("// spe", "c: REQ-AUTH-0001 (reviewed)\nfn expire_admin_session() {\n\n        end_after(15); // minutes\n}\n"),
    )
    .unwrap();
    assert_eq!(run(p, &["suspect", "--strict"]).code, 0);

    // The code changes.
    fs::write(
        p.join("src/auth.rs"),
        "// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(30);\n}\n",
    )
    .unwrap();
    let out = run(p, &["suspect"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("error[E016]"), "{}", out.stdout);
    assert!(out.stdout.contains("the code changed"), "{}", out.stdout);
    assert!(out.stdout.contains("--> src/auth.rs:1"), "{}", out.stdout);
    let v = json(&run(p, &["suspect", "--json"]));
    assert_eq!(v["suspect"], 1);
    assert_eq!(v["links"][0]["state"], "suspect_code");
    assert_eq!(v["links"][0]["symbol"], "expire_admin_session");

    assert_eq!(run(p, &["confirm", "REQ-AUTH-0001"]).code, 0);
    assert_eq!(run(p, &["suspect"]).code, 0);

    // The spec changes: every link to it is suspect.
    let file = auth_path(p, "admin-session-timeout");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("<describe the behavior>", "end idle admin sessions"),
    )
    .unwrap();
    let out = run(p, &["suspect"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("the spec changed"), "{}", out.stdout);
    assert_eq!(json(&run(p, &["suspect", "--json"]))["suspect"], 2);
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    assert_eq!(run(p, &["suspect", "--strict"]).code, 0);

    // The annotation goes away: an orphan, dropped by confirm.
    fs::write(p.join("src/auth.rs"), "fn expire_admin_session() {}\n").unwrap();
    let out = run(p, &["suspect", "--strict"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("orphaned"), "{}", out.stdout);
    let out = run(p, &["confirm", "--all"]);
    assert!(
        out.stdout.contains("dropped 1 confirmation"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["suspect", "--strict"]).code, 0);
}

// verifies: REQ-SUSPECT-0002.S1
#[test]
fn ci_reports_suspect_links_until_they_are_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    trace_project(p);
    fs::write(
        p.join("src/auth.rs"),
        "// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(15);\n}\n",
    )
    .unwrap();
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    commit_all(p, "main, with confirmed links");
    git(p, &["checkout", "-q", "-b", "feature"]);

    assert_eq!(run(p, &["ci", "--base", "main"]).code, 0);

    fs::write(
        p.join("src/auth.rs"),
        "// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(30);\n}\n",
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "main"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("error[E016]"), "{}", out.stdout);
    let v = json(&run(p, &["ci", "--base", "main", "--json"]));
    assert_eq!(v["new_findings"][0]["code"], "E016");
    assert_eq!(v["new_findings"][0]["path"], "src/auth.rs");

    assert_eq!(run(p, &["confirm", "REQ-AUTH-0001"]).code, 0);
    assert_eq!(run(p, &["ci", "--base", "main"]).code, 0);
}

const JUNIT_PASS: &str = r#"<?xml version="1.0"?>
<testsuites><testsuite name="s" tests="1">
<testcase classname="auth" name="idle"/>
</testsuite></testsuites>"#;

const JUNIT_FAIL: &str = r#"<?xml version="1.0"?>
<testsuites><testsuite name="s" tests="1">
<testcase classname="auth" name="idle"><failure message="boom"/></testcase>
</testsuite></testsuites>"#;

// verifies: REQ-RESULTS-0001.S1
#[test]
fn imported_test_results_say_which_scenarios_pass() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    fs::write(
        p.join("tests/auth.rs"),
        "// verifies: REQ-AUTH-0001.S1\n#[test]\nfn idle() {}\n",
    )
    .unwrap();
    fs::write(p.join("pass.xml"), JUNIT_PASS).unwrap();
    fs::write(p.join("fail.xml"), JUNIT_FAIL).unwrap();

    // `--require-pass` needs results first.
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("results import"), "{}", out.stderr);
    assert_eq!(run(p, &["results", "show"]).code, 2);

    let out = run(p, &["results", "import", "pass.xml"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("1 passed, 0 failed"), "{}", out.stdout);
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("passing:      1 of 2 (50%)"),
        "{}",
        out.stdout
    );
    let v = json(&run(p, &["coverage", "--json"]));
    assert_eq!(v["results"]["passing"], 1);
    assert_eq!(v["results"]["failing"].as_array().unwrap().len(), 0);
    // The percentage that counts is the passing one.
    assert_eq!(
        run(p, &["coverage", "--require-pass", "--fail-under", "60"]).code,
        1
    );
    assert_eq!(run(p, &["coverage", "--fail-under", "60"]).code, 1);
    assert_eq!(run(p, &["coverage", "--fail-under", "50"]).code, 0);

    // A failing test fails the run with --require-pass only.
    assert_eq!(run(p, &["results", "import", "fail.xml"]).code, 0);
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("failing:"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-AUTH-0001.S1"), "{}", out.stdout);
    assert_eq!(run(p, &["coverage"]).code, 0);
    let out = run(p, &["results", "show"]);
    assert!(out.stdout.contains("FAIL auth::idle"), "{}", out.stdout);

    // A test can name its scenario in its own name, and go test -json works.
    fs::write(
        p.join("go.json"),
        concat!(
            "{\"Action\":\"pass\",\"Package\":\"p\",\"Test\":\"TestX [REQ-AUTH-0001",
            ".S2]\"}\n"
        ),
    )
    .unwrap();
    assert_eq!(
        run(p, &["results", "import", "go.json", "--replace"]).code,
        0
    );
    let v = json(&run(p, &["coverage", "--json"]));
    assert_eq!(v["results"]["passing"], 1);
    assert_eq!(v["results"]["tests"], 1);

    assert_eq!(run(p, &["results", "clear"]).code, 0);
    assert_eq!(run(p, &["results", "show"]).code, 2);
    fs::write(p.join("bad.txt"), "hello").unwrap();
    assert_eq!(run(p, &["results", "import", "bad.txt"]).code, 2);
    assert_eq!(run(p, &["results", "import", "missing.xml"]).code, 2);
}

// verifies: REQ-RESULTS-0001.S2
// verifies: REQ-RESULTS-0001.S3
#[test]
fn require_pass_counts_a_story_only_when_its_test_passed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("tests")).unwrap();
    fs::create_dir_all(p.join("specs/stories")).unwrap();
    let story = "---\nid: US-A-0001\ntype: user-story\n---\n# One\n";
    fs::write(p.join("specs/stories/one.md"), story).unwrap();
    // The marker is built here so that this file does not read as naming the story.
    let test = format!("// {}: US-A-0001\n#[test]\nfn idle() {{}}\n", "verifies");
    fs::write(p.join("tests/auth.rs"), test).unwrap();
    fs::write(p.join("pass.xml"), JUNIT_PASS).unwrap();
    fs::write(p.join("fail.xml"), JUNIT_FAIL).unwrap();
    let gate = ["coverage", "--require-pass", "--fail-under", "100"];

    assert_eq!(run(p, &["results", "import", "pass.xml"]).code, 0);
    let out = run(p, &gate);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("statements: 1 of 1 (100%)"),
        "{}",
        out.stdout
    );

    assert_eq!(run(p, &["results", "import", "fail.xml"]).code, 0);
    let out = run(p, &gate);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("failing:\n  US-A-0001"),
        "{}",
        out.stdout
    );
    // A failing test fails the run even without a threshold.
    assert_eq!(run(p, &["coverage", "--require-pass"]).code, 1);
    assert_eq!(run(p, &["coverage", "--fail-under", "100"]).code, 0);

    // A story only a test-case node verifies has no result of its own.
    fs::remove_file(p.join("tests/auth.rs")).unwrap();
    let case = "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: US-A-0001\n---\n# Case\n";
    fs::write(p.join("specs/stories/case.md"), case).unwrap();
    assert_eq!(run(p, &["coverage", "--fail-under", "100"]).code, 0);
    let out = run(p, &gate);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("with no test result:\n  US-A-0001"),
        "{}",
        out.stdout
    );
    let v = json(&run(p, &["coverage", "--json"]));
    assert_eq!(v["results"]["nodes_passing"], 0);
    assert_eq!(v["results"]["nodes_without_test"][0], "US-A-0001");
}

// verifies: REQ-FORMAT-0010.S6
#[test]
fn an_ignore_glob_that_cannot_be_read_stops_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("ignore:\n- 'specs/templates'\n- 'specs/[x'\n");
    fs::write(&config, text).unwrap();
    let out = run(p, &["check"]);
    assert_ne!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stderr.contains("ignore:") && out.stderr.contains("specs/[x"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-FORMAT-0010.S4
// verifies: REQ-IDS-0004.S3
#[test]
fn a_revision_is_read_with_the_ignore_and_ids_of_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str(
        "ignore:\n- 'specs/templates/**'\nids:\n  T: { pattern: 'T[0-9]{2}', node: true }\n",
    );
    fs::write(&config, text).unwrap();
    fs::create_dir_all(p.join("specs/templates")).unwrap();
    // Read as a node, the template would have a dangling link.
    fs::write(
        p.join("specs/templates/story.md"),
        "---\nid: US-T-0001\ntype: user-story\nlinks:\n  verifies: US-NOPE-0001\n---\n# T\n",
    )
    .unwrap();
    fs::write(
        p.join("specs/threat.md"),
        "---\nid: T06\ntype: threat\n---\n# A threat\n",
    )
    .unwrap();
    fs::write(
        p.join("specs/case.md"),
        "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: T06\n---\n# Case\n",
    )
    .unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "base"]);

    let out = run(p, &["diff", "main"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("no changes to any node"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("0 new, 0 fixed"), "{}", out.stdout);
    let out = run(p, &["ci", "--base", "main", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("0 fixed"), "{}", out.stdout);

    // A change to the template is not a change to a node, and a real change still is one.
    fs::write(
        p.join("specs/templates/story.md"),
        "---\nid: US-A-0009\n---\n",
    )
    .unwrap();
    fs::remove_file(p.join("specs/case.md")).unwrap();
    let out = run(p, &["diff", "main"]);
    assert!(out.stdout.contains("TC-A-0001"), "{}", out.stdout);
    assert!(!out.stdout.contains("US-"), "{}", out.stdout);
}

// verifies: REQ-RELEASE-0002.S3
#[test]
fn a_release_waits_for_confirmed_links_and_passing_tests() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    trace_project(p);
    assert_eq!(run(p, &["modules", "add", "releases"]).code, 0);
    fs::write(
        p.join("tests/auth.rs"),
        "// verifies: REQ-AUTH-0001.S1\n#[test]\nfn idle() {}\n",
    )
    .unwrap();
    fs::write(p.join("pass.xml"), JUNIT_PASS).unwrap();
    fs::write(p.join("fail.xml"), JUNIT_FAIL).unwrap();
    fs::write(p.join(".gitignore"), ".oxispec/cache/\n*.xml\n").unwrap();
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 0);
    commit_all(p, "release 0.1.0");
    assert_eq!(run(p, &["results", "import", "pass.xml"]).code, 0);

    let out = run(p, &["release", "check", "0.1.0"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    for gate in ["no-suspect-links", "tests-passing", "results-current"] {
        assert!(out.stdout.contains(gate), "{gate}: {}", out.stdout);
    }
    assert_eq!(run(p, &["release", "publish", "0.1.0"]).code, 0);

    // Code changes without being confirmed: the link is suspect.
    fs::write(
        p.join("src/auth.rs"),
        "/// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(30);\n}\n",
    )
    .unwrap();
    run(p, &["new", "requirement", "auth", "Password length"]);
    assert_eq!(run(p, &["release", "prepare", "0.2.0"]).code, 0);
    commit_all(p, "release 0.2.0");
    let out = run(p, &["release", "check", "0.2.0"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("FAIL no-suspect-links"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["release", "publish", "0.2.0"]).code, 1);

    // Confirmed, but the tests are from another commit: a warning only.
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    commit_all(p, "confirm");
    let out = run(p, &["release", "check", "0.2.0"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("warn results-current"),
        "{}",
        out.stdout
    );

    // A failing test blocks it.
    assert_eq!(run(p, &["results", "import", "fail.xml"]).code, 0);
    let out = run(p, &["release", "check", "0.2.0"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("FAIL tests-passing"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-AUTH-0001.S1"), "{}", out.stdout);
    assert_eq!(run(p, &["results", "import", "pass.xml"]).code, 0);

    // Publishing reads the committed code, not the working tree.
    fs::write(
        p.join("src/auth.rs"),
        "/// spec: REQ-AUTH-0001\nfn expire_admin_session() {\n    end_after(99);\n}\n",
    )
    .unwrap();
    assert_eq!(
        run(p, &["release", "check", "0.2.0"]).code,
        1,
        "the working tree is suspect"
    );
    let out = run(p, &["release", "publish", "0.2.0"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(release_tags(p).contains("specs-v0.2.0"));
}

// verifies: REQ-TRACE-0006.S1
#[test]
fn a_project_without_trace_annotations_has_no_trace_gates() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    release_project(p);
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 0);
    commit_all(p, "release");
    let out = run(p, &["release", "check", "0.1.0"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(!out.stdout.contains("no-suspect-links"), "{}", out.stdout);
}

fn skill_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|n| n == "SKILL.md") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

// verifies: REQ-AGENTS-0001.S1
#[test]
fn init_writes_skills_for_the_four_clients() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["init", "--preset", "standard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    for client in [".claude", ".cursor", ".github", ".gemini"] {
        let skill = p.join(client).join("skills/oxispec-explore/SKILL.md");
        let text = fs::read_to_string(&skill).unwrap_or_else(|_| panic!("{}", skill.display()));
        assert!(text.starts_with("---\nname: oxispec-explore\n"), "{text}");
    }
    assert!(!p.join(".agents").exists(), "not part of the default");
    // The standard preset has no releases module, so no release skill.
    assert!(!p.join(".claude/skills/oxispec-release").exists());
    assert!(
        p.join(".claude/skills/oxispec-sync-code/SKILL.md")
            .is_file()
    );
    let config = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    assert!(
        config.contains("agents:\n- claude\n- cursor\n- copilot\n- gemini"),
        "{config}"
    );
    let out = run(p, &["agents", "check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

// verifies: REQ-AGENTS-0001.S2
#[test]
fn init_can_choose_the_clients_or_none() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(
        p,
        &["init", "--preset", "standard", "--agents", "claude,agents"],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(p.join(".claude/skills/oxispec-explore/SKILL.md").is_file());
    assert!(p.join(".agents/skills/oxispec-explore/SKILL.md").is_file());
    assert!(!p.join(".cursor").exists());

    let dir = tempfile::tempdir().unwrap();
    let out = run(
        dir.path(),
        &["init", "--preset", "standard", "--agents", "none"],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!dir.path().join(".claude").exists());
    // Choosing none still leaves the commands to use later.
    let out = run(dir.path(), &["agents", "update", "--client", "cursor"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        dir.path()
            .join(".cursor/skills/oxispec-explore/SKILL.md")
            .is_file()
    );

    let dir = tempfile::tempdir().unwrap();
    let out = run(dir.path(), &["init", "--agents", "vim", "--with", "agents"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("unknown client `vim`"),
        "{}",
        out.stderr
    );
    let out = run(dir.path(), &["init", "--agents", "claude"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("`agents` module"), "{}", out.stderr);
}

// verifies: REQ-AGENTS-0002.S1
#[test]
fn a_project_without_the_agents_module_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    assert!(!p.join(".claude").exists());
    let out = run(p, &["agents", "update"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("modules add agents"), "{}", out.stderr);
    let out = run(p, &["modules", "add", "agents"]);
    assert!(out.stdout.contains("agents update"), "{}", out.stdout);
    assert_eq!(run(p, &["agents", "update"]).code, 0);
    // Only the skills for enabled modules: specs and core.
    assert!(p.join(".claude/skills/oxispec-propose/SKILL.md").is_file());
    assert!(!p.join(".claude/skills/oxispec-write-adr").exists());
}

// verifies: REQ-AGENTS-0002.S2
#[test]
fn update_keeps_hand_edits_and_check_reports_drift() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "claude"]).code,
        0
    );
    let skill = p.join(".claude/skills/oxispec-verify/SKILL.md");

    // Nothing changed: nothing is written.
    let out = run(p, &["agents", "update"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("0 written"), "{}", out.stdout);

    // A missing file is drift, and update restores it.
    fs::remove_file(&skill).unwrap();
    let out = run(p, &["agents", "check"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("oxispec-verify/SKILL.md: missing"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["agents", "update"]).code, 0);
    assert!(skill.is_file());

    // A hand edit is kept, reported, and replaced only with --force.
    let mine = format!(
        "{}\nOur team rule: ask before importing results.\n",
        fs::read_to_string(&skill).unwrap()
    );
    fs::write(&skill, &mine).unwrap();
    let out = run(p, &["agents", "check", "--json"]);
    assert_eq!(out.code, 1);
    let v = json(&out);
    assert_eq!(v["ok"], false);
    assert!(
        v["files"].as_array().unwrap().iter().any(
            |f| f["state"] == "edited" && f["path"] == ".claude/skills/oxispec-verify/SKILL.md"
        ),
        "{v}"
    );
    let out = run(p, &["agents", "update"]);
    assert_eq!(out.code, 1, "a skipped file is not a success");
    assert!(out.stdout.contains("edited by hand"), "{}", out.stdout);
    assert_eq!(fs::read_to_string(&skill).unwrap(), mine);
    let out = run(p, &["agents", "update", "--dry-run", "--force"]);
    assert!(
        out.stdout
            .contains("would write .claude/skills/oxispec-verify/SKILL.md"),
        "{}",
        out.stdout
    );
    assert_eq!(
        fs::read_to_string(&skill).unwrap(),
        mine,
        "dry run writes nothing"
    );
    assert_eq!(run(p, &["agents", "update", "--force"]).code, 0);
    assert_ne!(fs::read_to_string(&skill).unwrap(), mine);
    assert_eq!(run(p, &["agents", "check"]).code, 0);
}

// verifies: REQ-AGENTS-0002.S3
#[test]
fn project_notes_are_added_and_refresh_unedited_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(
            p,
            &["init", "--preset", "standard", "--agents", "claude,cursor"]
        )
        .code,
        0
    );
    fs::create_dir_all(p.join(".oxispec/agents")).unwrap();
    fs::write(
        p.join(".oxispec/agents/_all.md"),
        "Domains are auth, billing and audit.\n",
    )
    .unwrap();
    fs::write(
        p.join(".oxispec/agents/cursor.md"),
        "Run checks with the project task runner.\n",
    )
    .unwrap();

    // The files are untouched, so a new note is a safe refresh, but it is drift.
    assert_eq!(run(p, &["agents", "check"]).code, 1);
    assert_eq!(run(p, &["agents", "update"]).code, 0);
    let claude = fs::read_to_string(p.join(".claude/skills/oxispec-explore/SKILL.md")).unwrap();
    let cursor = fs::read_to_string(p.join(".cursor/skills/oxispec-explore/SKILL.md")).unwrap();
    assert!(
        claude.contains("## Project notes\n\nDomains are auth, billing and audit.\n"),
        "{claude}"
    );
    assert!(!claude.contains("task runner"));
    assert!(
        cursor.contains(
            "Domains are auth, billing and audit.\n\nRun checks with the project task runner."
        ),
        "{cursor}"
    );
    assert_eq!(run(p, &["agents", "check"]).code, 0);
}

// verifies: REQ-AGENTS-0003.S1
#[test]
fn export_writes_the_layouts_other_tools_read() {
    let dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let o = out_dir.path().to_str().unwrap();

    // Without --all it needs a project.
    let out = run(
        dir.path(),
        &["agents", "export", "--to", "ruler", "--out", o],
    );
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--all"), "{}", out.stderr);

    let out = run(
        dir.path(),
        &["agents", "export", "--to", "ruler", "--all", "--out", o],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out_dir
            .path()
            .join(".ruler/skills/oxispec-release/SKILL.md")
            .is_file()
    );

    // In a project, only the enabled modules' skills.
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let other = tempfile::tempdir().unwrap();
    let out = run(
        p,
        &[
            "agents",
            "export",
            "--to",
            "skills-repo",
            "--out",
            other.path().to_str().unwrap(),
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        other
            .path()
            .join("skills/oxispec-explore/SKILL.md")
            .is_file()
    );
    assert!(!other.path().join("skills/oxispec-release").exists());
}

// verifies: REQ-AGENTS-0003.S2
#[test]
fn the_published_skills_folder_matches_the_generator() {
    let generated = tempfile::tempdir().unwrap();
    let out = run(
        generated.path(),
        &[
            "agents",
            "export",
            "--to",
            "skills-repo",
            "--all",
            "--out",
            generated.path().to_str().unwrap(),
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
    let relative = |root: &Path| -> Vec<(String, String)> {
        skill_files(root)
            .into_iter()
            .map(|f| {
                let rel = f
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
                (rel, text)
            })
            .collect()
    };
    let want = relative(&generated.path().join("skills"));
    let have = relative(&committed);
    assert_eq!(
        have.iter().map(|(p, _)| p).collect::<Vec<_>>(),
        want.iter().map(|(p, _)| p).collect::<Vec<_>>(),
        "skills/ lists other skills than the generator. Run: cargo run -- agents export --to skills-repo --all"
    );
    for ((path, have), (_, want)) in have.iter().zip(&want) {
        assert_eq!(
            have, want,
            "skills/{path} is out of date. Run: cargo run -- agents export --to skills-repo --all"
        );
    }
}

/// The commands that skills tell an agent to run, as written in code spans and fences.
fn invocations(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("oxispec ") {
            found.push(line.trim().to_string());
        }
        for (i, span) in line.split('`').enumerate() {
            if i % 2 == 1 && span.starts_with("oxispec ") {
                found.push(span.to_string());
            }
        }
    }
    found
}

// verifies: REQ-AGENTS-0003.S3
#[test]
fn every_command_a_skill_names_exists() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(
        dir.path(),
        &[
            "agents",
            "export",
            "--to",
            "skills-repo",
            "--all",
            "--out",
            dir.path().to_str().unwrap(),
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let mut checked = 0;
    for file in skill_files(dir.path()) {
        let text = fs::read_to_string(&file).unwrap();
        for command in invocations(&text) {
            let words: Vec<&str> = command.split_whitespace().skip(1).collect();
            let mut path: Vec<&str> = words
                .iter()
                .copied()
                .take_while(|w| {
                    w.starts_with(|c: char| c.is_ascii_lowercase())
                        && w.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                })
                .take(3)
                .collect();
            assert!(
                !path.is_empty(),
                "{}: `{command}` names no command",
                file.display()
            );
            // The longest run of words that is a command: the rest are arguments.
            let help = loop {
                let mut args = path.clone();
                args.push("--help");
                let help = run(dir.path(), &args);
                if help.code == 0 || path.len() == 1 {
                    break help;
                }
                path.pop();
            };
            assert_eq!(
                help.code,
                0,
                "{}: `{command}` is not a command\n{}",
                file.display(),
                help.stderr
            );
            for flag in words.iter().filter(|w| w.starts_with("--")) {
                let flag = flag.split('=').next().unwrap();
                assert!(
                    help.stdout.contains(flag),
                    "{}: `{command}` uses {flag}, which `{}` does not have",
                    file.display(),
                    path.join(" ")
                );
            }
            checked += 1;
        }
    }
    assert!(
        checked >= 40,
        "only {checked} commands found; is the scanner broken?"
    );
}

/// Runs `oxispec mcp` with these requests on stdin, and returns what it printed, one value per line.
fn mcp(dir: &Path, flags: &[&str], requests: &[serde_json::Value]) -> Vec<serde_json::Value> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .arg("mcp")
        .args(flags)
        .current_dir(dir)
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("binary runs");
    {
        let mut stdin = child.stdin.take().unwrap();
        for r in requests {
            writeln!(stdin, "{r}").unwrap();
        }
        // Dropping stdin ends the input, and the server stops.
    }
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("not JSON: {l}: {e}")))
        .collect()
}

fn rpc(id: u32, method: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// Calls one tool, and returns whether it failed and its text.
fn call_tool(dir: &Path, name: &str, args: serde_json::Value) -> (bool, String) {
    let replies = mcp(
        dir,
        &[],
        &[rpc(
            1,
            "tools/call",
            serde_json::json!({"name": name, "arguments": args}),
        )],
    );
    let r = &replies[0];
    assert!(r.get("error").is_none(), "{r}");
    (
        r["result"]["isError"].as_bool().unwrap(),
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string(),
    )
}

fn tool_names(replies: &[serde_json::Value]) -> Vec<String> {
    replies.iter().find(|r| r["id"] == 2).unwrap()["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}

// verifies: REQ-MCP-0002.S1, REQ-MCP-0002.S2
#[test]
fn mcp_speaks_the_protocol_and_lists_tools_by_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let replies = mcp(
        p,
        &[],
        &[
            rpc(
                1,
                "initialize",
                serde_json::json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
            ),
            serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            rpc(2, "tools/list", serde_json::json!({})),
            rpc(3, "ping", serde_json::json!({})),
        ],
    );
    // The notification gets no answer.
    assert_eq!(replies.len(), 3, "{replies:?}");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "oxispec");
    assert!(
        replies[0]["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("person approves")
    );
    let names = tool_names(&replies);
    for want in [
        "spec_search",
        "spec_get",
        "spec_neighbors",
        "spec_context",
        "spec_check",
        "spec_history",
        "spec_diff",
        "spec_trace",
        "spec_propose_change",
    ] {
        assert!(names.contains(&want.to_string()), "{want} in {names:?}");
    }
    // A version the server does not know gets its newest one.
    let replies = mcp(
        p,
        &[],
        &[rpc(
            1,
            "initialize",
            serde_json::json!({"protocolVersion": "1999-01-01"}),
        )],
    );
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");

    // Read-only leaves out the tool that writes.
    let replies = mcp(
        p,
        &["--read-only"],
        &[rpc(2, "tools/list", serde_json::json!({}))],
    );
    let names = tool_names(&replies);
    assert!(!names.contains(&"spec_propose_change".to_string()));
    assert!(names.contains(&"spec_get".to_string()));

    // No tests module, no trace tool.
    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--with", "mcp"]).code, 0);
    let replies = mcp(
        other.path(),
        &[],
        &[rpc(2, "tools/list", serde_json::json!({}))],
    );
    assert!(!tool_names(&replies).contains(&"spec_trace".to_string()));
}

// verifies: REQ-MCP-0006.S1
#[test]
fn mcp_needs_its_module_and_answers_bad_messages_with_errors() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let out = run(p, &["mcp"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("modules add mcp"), "{}", out.stderr);

    assert_eq!(run(p, &["modules", "add", "mcp"]).code, 0);
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .arg("mcp")
        .current_dir(p)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "this is not json").unwrap();
        writeln!(
            stdin,
            "{}",
            rpc(7, "resources/subscribe", serde_json::json!({}))
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            rpc(8, "tools/call", serde_json::json!({"name": "spec_nope"}))
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let replies: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["id"], 7);
    assert_eq!(replies[1]["error"]["code"], -32601);
    assert_eq!(replies[2]["error"]["code"], -32602);
}

// verifies: REQ-MCP-0001.S1
#[test]
fn mcp_read_tools_return_the_same_answers_as_the_commands() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let (failed, text) = call_tool(p, "spec_get", serde_json::json!({"id": "REQ-AUTH-0001"}));
    assert!(!failed, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["node"]["id"], "REQ-AUTH-0001");
    assert!(
        v["text"].as_str().unwrap().contains("### Requirement:"),
        "the file text is included"
    );
    // A scenario ID reads its node.
    let (failed, _) = call_tool(p, "spec_get", serde_json::json!({"id": "REQ-AUTH-0001.S1"}));
    assert!(!failed);
    let (failed, text) = call_tool(p, "spec_get", serde_json::json!({"id": "REQ-NOPE-0001"}));
    assert!(failed);
    assert!(text.contains("no node with id"), "{text}");
    // At an older revision.
    let (failed, text) = call_tool(
        p,
        "spec_get",
        serde_json::json!({"id": "REQ-AUTH-0001", "at": "HEAD~3"}),
    );
    assert!(!failed, "{text}");
    assert!(text.contains("\"status\": \"draft\""), "{text}");

    let (failed, text) = call_tool(
        p,
        "spec_search",
        serde_json::json!({"query": "Postgres", "type": "adr"}),
    );
    assert!(!failed, "{text}");
    assert!(text.contains("ADR-0001"), "{text}");

    let (failed, text) = call_tool(p, "spec_neighbors", serde_json::json!({"id": "ADR-0001"}));
    assert!(!failed, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["neighbors"][0]["id"], "REQ-AUTH-0001");
    assert_eq!(v["neighbors"][0]["link"], "decided-by");
    assert_eq!(v["neighbors"][0]["incoming"], true);

    let (failed, text) = call_tool(p, "spec_check", serde_json::json!({}));
    assert!(!failed, "{text}");
    assert!(text.contains("\"errors\": 0"), "{text}");

    let (failed, text) = call_tool(
        p,
        "spec_history",
        serde_json::json!({"id": "REQ-AUTH-0001", "limit": 2}),
    );
    assert!(!failed, "{text}");
    assert!(
        text.contains("commits") || text.contains("subject"),
        "{text}"
    );

    let (failed, text) = call_tool(p, "spec_diff", serde_json::json!({"from": "HEAD~2"}));
    assert!(!failed, "{text}");
    assert!(text.contains("REQ-AUTH-0002"), "{text}");

    let (failed, text) = call_tool(p, "spec_trace", serde_json::json!({}));
    assert!(!failed, "{text}");
}

// verifies: REQ-MCP-0003.S1, REQ-MCP-0003.S2
#[test]
fn mcp_refuses_arguments_that_could_be_read_as_options() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);
    for (tool, args) in [
        ("spec_diff", serde_json::json!({"from": "--output=x"})),
        ("spec_check", serde_json::json!({"at": "-x"})),
        ("spec_get", serde_json::json!({"id": "--help"})),
        (
            "spec_history",
            serde_json::json!({"id": "REQ-AUTH-0001 --all"}),
        ),
        (
            "spec_search",
            serde_json::json!({"query": "x", "type": "--json"}),
        ),
        ("spec_context", serde_json::json!({"ids": []})),
        ("spec_search", serde_json::json!({"limit": 5})),
        (
            "spec_neighbors",
            serde_json::json!({"id": "REQ-AUTH-0001", "depth": 99}),
        ),
    ] {
        let (failed, text) = call_tool(p, tool, args.clone());
        assert!(failed, "{tool} {args}: {text}");
    }
    // A search for words that look like an option is a search, not an option.
    let (failed, text) = call_tool(p, "spec_search", serde_json::json!({"query": "--help"}));
    assert!(!failed, "{text}");
}

// verifies: REQ-MCP-0004.S1, REQ-MCP-0004.S2, REQ-MCP-0004.S3
#[test]
fn mcp_proposes_a_draft_change_set_and_never_approves() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let (failed, text) = call_tool(
        p,
        "spec_propose_change",
        serde_json::json!({"title": "Tighten timeouts", "why": "Admins stay signed in too long.", "changes": ["REQ-AUTH-0001"]}),
    );
    assert!(!failed, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["status"], "draft");
    let id = v["id"].as_str().unwrap();
    let file = fs::read_to_string(p.join(v["path"].as_str().unwrap())).unwrap();
    assert!(file.contains("status: draft"), "{file}");
    assert!(
        file.contains("## Why\n\nAdmins stay signed in too long."),
        "{file}"
    );
    assert!(
        file.contains("changes:") && file.contains("REQ-AUTH-0001"),
        "{file}"
    );
    assert!(!file.contains("approved_by"));
    assert_eq!(run(p, &["check"]).code, 0);
    let out = run(p, &["change", "list", "--json"]);
    assert!(out.stdout.contains(id), "{}", out.stdout);

    // An unknown target writes nothing at all.
    let before = git_status(p);
    let (failed, text) = call_tool(
        p,
        "spec_propose_change",
        serde_json::json!({"title": "Other", "changes": ["REQ-AUTH-0001", "REQ-NOPE-0009"]}),
    );
    assert!(failed);
    assert!(text.contains("nothing was written"), "{text}");
    assert_eq!(git_status(p), before);

    for bad in ["", "-flag", "two\nlines"] {
        let (failed, _) = call_tool(p, "spec_propose_change", serde_json::json!({"title": bad}));
        assert!(failed, "{bad:?}");
    }

    // Read-only refuses the call itself.
    let replies = mcp(
        p,
        &["--read-only"],
        &[rpc(
            1,
            "tools/call",
            serde_json::json!({"name": "spec_propose_change", "arguments": {"title": "X"}}),
        )],
    );
    assert_eq!(replies[0]["error"]["code"], -32602);
}

// verifies: REQ-CONTEXT-0002.S1
#[test]
fn context_fills_a_budget_nearest_first_and_lists_what_did_not_fit() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_history(p);

    let out = run(p, &["context", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.starts_with("# Context pack:"), "{}", out.stdout);
    let first = out
        .stdout
        .find("## REQ-AUTH-0001")
        .expect("the node asked for");
    let adr = out
        .stdout
        .find("## ADR-0001")
        .expect("the decision behind it");
    assert!(first < adr);
    assert!(out.stdout.contains("asked for"));
    assert!(
        out.stdout.contains("REQ-AUTH-0001 decided-by ADR-0001"),
        "{}",
        out.stdout
    );

    let out = run(p, &["context", "REQ-AUTH-0001", "--json", "--budget", "60"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["schema_version"], 1);
    assert!(v["used"].as_u64().unwrap() <= 60, "{v}");
    assert_eq!(v["items"][0]["id"], "REQ-AUTH-0001");
    assert!(
        !v["pointers"].as_array().unwrap().is_empty(),
        "what does not fit is listed: {v}"
    );

    // At an older revision, and with a depth of 0 only what was asked for.
    let out = run(
        p,
        &[
            "context",
            "REQ-AUTH-0001",
            "--depth",
            "0",
            "--at",
            "HEAD~3",
            "--json",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(json(&out)["items"].as_array().unwrap().len(), 1);

    let out = run(p, &["context", "REQ-NOPE-0001"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("no node with id REQ-NOPE-0001"),
        "{}",
        out.stderr
    );
}

/// A repository with a vocabulary and one accepted claim on `main`, and a branch.
fn claims_project(p: &Path) {
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(p, &["new", "vocabulary", "Auth words"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("VOC-0001"), "{}", out.stdout);
    let vocab = p.join("oxispec/vocabulary/0001-auth-words.md");
    let text = fs::read_to_string(&vocab).unwrap();
    fs::write(
        &vocab,
        text.replace("# session.idle_timeout", "session.idle_timeout")
            .replace("# role", "role"),
    )
    .unwrap();
    run(p, &["new", "requirement", "auth", "Default timeout"]);
    add_claims(p, "default-timeout", "for *: session.idle_timeout == 30m\n");
    commit_all(p, "a vocabulary and one claim");
    git(p, &["checkout", "-q", "-b", "feature"]);
}

/// Accepts the requirement in `slug.md` and puts a `claims` block at its end.
fn add_claims(p: &Path, slug: &str, claims: &str) {
    let file = auth_path(p, slug);
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        format!(
            "{}\n```claims\n{claims}```\n",
            text.replace("status: draft", "status: accepted")
        ),
    )
    .unwrap();
}

// verifies: REQ-CLAIMS-0001.S1
#[test]
fn check_finds_a_conflict_between_claims_and_an_overrides_link_settles_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    claims_project(p);
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    run(p, &["new", "requirement", "auth", "Admin timeout"]);
    add_claims(
        p,
        "admin-timeout",
        "for role = admin: session.idle_timeout <= 15m\n",
    );
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E019"), "{}", out.stdout);
    assert!(out.stdout.contains("when role = admin"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-AUTH-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-AUTH-0002"), "{}", out.stdout);

    let out = run(p, &["check", "--json"]);
    let v = json(&out);
    let conflict = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["code"] == "E019")
        .expect("a conflict");
    assert_eq!(conflict["severity"], "error");
    assert_eq!(conflict["id"], "REQ-AUTH-0001");

    // The narrow requirement wins where it applies, so the conflict is intended.
    let out = run(p, &["link", "REQ-AUTH-0002", "overrides", "REQ-AUTH-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

// verifies: REQ-CLAIMS-0003.S1
#[test]
fn a_claim_that_cannot_be_read_is_an_error_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    claims_project(p);
    run(p, &["new", "requirement", "auth", "Loose"]);
    add_claims(p, "loose", "for role = admin: session.idle_timeout <= 15\n");
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E017"), "{}", out.stdout);
    assert!(out.stdout.contains("write a unit"), "{}", out.stdout);
    assert!(out.stdout.contains("auth/loose.md:14"), "{}", out.stdout);
}

// verifies: REQ-CLAIMS-0002.S1
#[test]
fn claims_lists_the_vocabulary_with_its_claims_and_the_share_of_requirements() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    claims_project(p);
    run(p, &["new", "requirement", "auth", "No claims yet"]);

    let out = run(p, &["claims"]);
    assert_eq!(out.code, 0, "{}{}", out.stderr, out.stdout);
    let text = out.stdout;
    assert!(
        text.contains("session.idle_timeout (duration), declared in VOC-0001"),
        "{text}"
    );
    assert!(text.contains("role (enum: admin, user, guest)"), "{text}");
    assert!(
        text.contains("for *: session.idle_timeout == 30m"),
        "{text}"
    );
    assert!(text.contains("no claims"), "{text}");
    assert!(
        text.contains("1 of 2 requirements have claims (50%)"),
        "{text}"
    );

    let v = json(&run(p, &["claims", "--json"]));
    assert_eq!(v["variables"].as_array().unwrap().len(), 2);
    assert_eq!(v["claims_percent"], 50.0);
    let timeout = &v["variables"][1];
    assert_eq!(timeout["name"], "session.idle_timeout");
    assert_eq!(timeout["type"], "duration");
    assert_eq!(timeout["claims"][0]["node"], "REQ-AUTH-0001");
    assert_eq!(timeout["claims"][0]["modality"], "must");
    assert_eq!(timeout["claims"][0]["active"], true);

    let v = json(&run(p, &["claims", "--json", "--var", "role"]));
    assert_eq!(v["variables"].as_array().unwrap().len(), 1);
    let out = run(p, &["claims", "--var", "nope"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("no variable `nope`"), "{}", out.stderr);
}

// verifies: REQ-CI-0004.S1
#[test]
fn ci_reports_a_new_conflict_once_and_not_again_after_it_is_merged() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    claims_project(p);
    run(p, &["new", "requirement", "auth", "Admin timeout"]);
    add_claims(
        p,
        "admin-timeout",
        "for role = admin: session.idle_timeout <= 15m\n",
    );
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["errors"], 1);
    assert_eq!(v["new_findings"][0]["code"], "E019");

    // Merged, the conflict is there but it is not new.
    commit_all(p, "the admin timeout");
    git(p, &["checkout", "-q", "-b", "next"]);
    run(p, &["new", "requirement", "auth", "Something else"]);
    let out = run(p, &["ci", "--base", "feature", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["errors"], 0);
    assert_eq!(v["existing_findings"], 1);

    // Moving the claim down the file does not make it new either.
    let file = auth_path(p, "admin-timeout");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("### Requirement", "A paragraph above.\n\n### Requirement"),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "feature", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

// verifies: REQ-MODULES-0001.S1
#[test]
fn claims_need_their_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    for args in [&["new", "vocabulary", "Words"][..], &["claims"][..]] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains("consistency"), "{}", out.stderr);
    }
    assert_eq!(run(p, &["modules", "add", "consistency"]).code, 0);
    assert_eq!(run(p, &["new", "vocabulary", "Words"]).code, 0);
    assert!(p.join("oxispec/vocabulary").is_dir());
}

// verifies: REQ-MODULES-0001.S2
#[test]
fn mcp_offers_the_claims_tool_with_its_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    claims_project(p);
    let listed = |p: &Path| {
        tool_names(&mcp(
            p,
            &[],
            &[
                rpc(
                    1,
                    "initialize",
                    serde_json::json!({"protocolVersion": "2025-06-18"}),
                ),
                rpc(2, "tools/list", serde_json::json!({})),
            ],
        ))
    };
    assert!(listed(p).contains(&"spec_claims".to_string()));

    let (is_error, text) = call_tool(
        p,
        "spec_claims",
        serde_json::json!({"variable": "session.idle_timeout"}),
    );
    assert!(!is_error, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["variables"][0]["name"], "session.idle_timeout");
    assert_eq!(v["variables"][0]["claims"][0]["node"], "REQ-AUTH-0001");

    // An argument that could be read as an option is refused.
    let (is_error, text) = call_tool(p, "spec_claims", serde_json::json!({"variable": "--json"}));
    assert!(is_error, "{text}");

    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--preset", "minimal"]).code, 0);
    assert_eq!(run(other.path(), &["modules", "add", "mcp"]).code, 0);
    assert!(!listed(other.path()).contains(&"spec_claims".to_string()));
}

const ORDER_MACHINE: &str = "initial: created
states: [created, paid, shipped, delivered, cancelled]
final: [delivered, cancelled]
transitions:
  - {from: created, event: pay, to: paid, implements: [REQ-AUTH-0001]}
  - {from: paid, event: ship, to: shipped}
  - {from: shipped, event: deliver, to: delivered}
  - {from: created, event: cancel, to: cancelled}
  - {from: paid, event: cancel, to: cancelled}
";

/// A repository on `main` with a requirement and the machine SM-0001 as a new file,
/// whose block is `ORDER_MACHINE` followed by `properties`.
fn machine_project(p: &Path, properties: &str) {
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    run(p, &["new", "requirement", "auth", "Login"]);
    let out = run(p, &["new", "machine", "Order"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("SM-0001"), "{}", out.stdout);
    let file = p.join("oxispec/machines/0001-order.md");
    fs::write(
        &file,
        format!(
            "---\nid: SM-0001\ntype: state-machine\nstatus: accepted\n---\n# SM-0001: Order\n\n```statemachine\n{ORDER_MACHINE}properties:\n{properties}```\n"
        ),
    )
    .unwrap();
}

// verifies: REQ-MACHINE-0001.S1
#[test]
fn a_new_machine_passes_check_and_a_broken_property_comes_with_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    assert_eq!(run(p, &["new", "machine", "Order"]).code, 0);
    let out = run(p, &["check"]);
    assert!(!out.stdout.contains("SM-0001"), "{}", out.stdout);

    let file = p.join("oxispec/machines/0001-order.md");
    fs::write(
        &file,
        format!(
            "---\nid: SM-0001\ntype: state-machine\nstatus: accepted\n---\n# SM-0001: Order\n\n```statemachine\n{ORDER_MACHINE}properties:\n  - never cancel after shipped\n  - {{rule: never cancel after paid, from: REQ-AUTH-9999}}\n```\n"
        ),
    )
    .unwrap();
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    let findings = v["findings"].as_array().unwrap();
    let codes: Vec<_> = findings
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"E023"), "{codes:?}");
    assert!(codes.contains(&"E024"), "{codes:?}");
    let e023 = findings.iter().find(|f| f["code"] == "E023").unwrap();
    assert!(
        e023["message"]
            .as_str()
            .unwrap()
            .contains("created -pay-> paid -cancel-> cancelled"),
        "{e023}"
    );
}

// verifies: REQ-MACHINE-0002.S1
#[test]
fn machine_lists_shows_draws_and_writes_tests() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    machine_project(
        p,
        "  - never cancel after shipped\n  - never cancel after paid\n",
    );

    let out = run(p, &["machine"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains("SM-0001        5 states, 5 transitions, 2 properties (1 violated)"),
        "{}",
        out.stdout
    );

    let out = run(p, &["machine", "SM-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("created -pay-> paid"), "{}", out.stdout);
    assert!(out.stdout.contains("holds     never cancel after shipped"));
    assert!(
        out.stdout
            .contains("violated  never cancel after paid: created -pay-> paid -cancel-> cancelled"),
        "{}",
        out.stdout
    );

    let v = json(&run(p, &["machine", "SM-0001", "--json"]));
    let m = &v["machines"][0];
    assert_eq!(m["id"], "SM-0001");
    assert_eq!(m["properties"][0]["holds"], true);
    assert_eq!(m["properties"][1]["holds"], false);
    assert_eq!(
        m["properties"][1]["counterexample"]["steps"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let out = run(p, &["machine", "SM-0001", "--diagram"]);
    assert!(
        out.stdout.starts_with("stateDiagram-v2\n"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("paid --> shipped: ship"));

    let v = json(&run(p, &["machine", "SM-0001", "--tests", "--json"]));
    assert_eq!(v["tests"].as_array().unwrap().len(), 5);
    assert_eq!(v["total"], 5);
    assert_eq!(v["truncated"], false);
    assert_eq!(v["tests"][0]["implements"][0], "REQ-AUTH-0001");

    let v = json(&run(
        p,
        &["machine", "SM-0001", "--tests", "--limit", "2", "--json"],
    ));
    assert_eq!(v["tests"].as_array().unwrap().len(), 2);
    assert_eq!(v["total"], 5);
    assert_eq!(v["truncated"], true);
    let out = run(p, &["machine", "SM-0001", "--tests", "--limit", "2"]);
    assert!(out.stdout.contains("2 of 5 tests shown"), "{}", out.stdout);

    let out = run(p, &["machine", "SM-9999"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("no state machine `SM-9999`"));
    let out = run(p, &["machine", "--diagram"]);
    assert_eq!(out.code, 2);
}

// verifies: REQ-CI-0004.S2
#[test]
fn ci_reports_a_new_broken_property_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    machine_project(p, "  - never cancel after shipped\n");
    commit_all(p, "an order machine");
    git(p, &["checkout", "-q", "-b", "feature"]);
    let file = p.join("oxispec/machines/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("never cancel after shipped", "never cancel after paid"),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert_eq!(json(&out)["new_findings"][0]["code"], "E023");

    // Merged, the violation is there but it is not new, even when the block moves down.
    commit_all(p, "break the property");
    git(p, &["checkout", "-q", "-b", "next"]);
    let moved = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        moved.replace("# SM-0001: Order", "# SM-0001: Order\n\nA paragraph above."),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "feature", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(json(&out)["existing_findings"], 1);
}

// verifies: REQ-MODULES-0001.S1
#[test]
fn machines_need_their_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    for args in [&["new", "machine", "Order"][..], &["machine"][..]] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains("statemachines"), "{}", out.stderr);
    }
    assert_eq!(run(p, &["modules", "add", "statemachines"]).code, 0);
    assert_eq!(run(p, &["new", "machine", "Order"]).code, 0);
    assert!(p.join("oxispec/machines").is_dir());
}

// verifies: REQ-MODULES-0001.S2
#[test]
fn mcp_offers_the_machine_tool_with_its_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    machine_project(p, "  - never cancel after paid\n");
    let (is_error, text) = call_tool(p, "spec_machine", serde_json::json!({}));
    assert!(!is_error, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["machines"][0]["id"], "SM-0001");

    let (is_error, text) = call_tool(
        p,
        "spec_machine",
        serde_json::json!({"id": "SM-0001", "view": "diagram"}),
    );
    assert!(!is_error, "{text}");
    assert!(text.starts_with("stateDiagram-v2"), "{text}");

    let (is_error, text) = call_tool(p, "spec_machine", serde_json::json!({"view": "tests"}));
    assert!(is_error, "{text}");

    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--preset", "minimal"]).code, 0);
    assert_eq!(run(other.path(), &["modules", "add", "mcp"]).code, 0);
    let names = tool_names(&mcp(
        other.path(),
        &[],
        &[
            rpc(
                1,
                "initialize",
                serde_json::json!({"protocolVersion": "2025-06-18"}),
            ),
            rpc(2, "tools/list", serde_json::json!({})),
        ],
    ));
    assert!(!names.contains(&"spec_machine".to_string()));
}

/// Writes an architecture element or environment as a node.
fn arch_node(p: &Path, file: &str, id: &str, ty: &str, block: &str) {
    let path = p.join("oxispec/architecture").join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!(
            "---\nid: {id}\ntype: {ty}\nstatus: accepted\n---\n# {id}\n\n```architecture\n{block}```\n"
        ),
    )
    .unwrap();
}

/// A shop: web and API containers and a database in one system, a customer and a payment system.
fn architecture_project(p: &Path) {
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    arch_node(p, "shop.md", "C4-0001", "system", "name: Shop\n");
    arch_node(
        p,
        "web.md",
        "C4-0002",
        "container",
        "name: Web\ntechnology: React\nowner: web\nparent: C4-0001\nuses:\n  - {to: C4-0003, description: calls, technology: HTTPS}\n",
    );
    arch_node(
        p,
        "api.md",
        "C4-0003",
        "container",
        "name: Orders API\ntechnology: Go\nowner: orders\nparent: C4-0001\nuses:\n  - {to: C4-0004, description: reads and writes}\n  - {to: C4-0006, description: charges cards}\n",
    );
    arch_node(
        p,
        "db.md",
        "C4-0004",
        "container",
        "name: Orders DB\ntechnology: Postgres\nowner: orders\nparent: C4-0001\n",
    );
    arch_node(
        p,
        "customer.md",
        "C4-0005",
        "person",
        "name: Customer\nuses:\n  - {to: C4-0002, description: browses}\n",
    );
    arch_node(p, "payments.md", "C4-0006", "system", "name: Payments\n");
    arch_node(
        p,
        "prod.md",
        "DEP-0001",
        "deployment-environment",
        "name: Production\nnodes:\n  - {id: eks, kind: kubernetes, region: eu-west-1, hosts: [C4-0002, C4-0003]}\n  - {id: rds, hosts: [C4-0004]}\n",
    );
}

// verifies: REQ-ARCHITECTURE-0001.S1
#[test]
fn new_architecture_writes_elements_and_a_container_needs_its_parent() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(p, &["new", "architecture", "system", "Shop"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("C4-0001"), "{}", out.stdout);
    assert!(p.join("oxispec/architecture/0001-shop.md").is_file());
    let out = run(p, &["new", "architecture", "environment", "Production"]);
    assert!(out.stdout.contains("DEP-0001"), "{}", out.stdout);
    assert_eq!(run(p, &["check"]).code, 0);

    assert_eq!(run(p, &["new", "architecture", "container", "Web"]).code, 0);
    let out = run(p, &["check", "--json"]);
    let v = json(&out);
    let messages: Vec<_> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m == "container C4-0002: has no `parent`, which must be a system"),
        "{messages:?}"
    );
}

// verifies: REQ-ARCHITECTURE-0002.S1
#[test]
fn architecture_lists_and_draws_views_from_one_model() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    architecture_project(p);
    assert_eq!(run(p, &["check"]).code, 0);

    let out = run(p, &["architecture"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("container"), "{}", out.stdout);
    assert!(
        out.stdout.contains("Orders API [Go] in C4-0001"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("environment DEP-0001"),
        "{}",
        out.stdout
    );

    let v = json(&run(p, &["architecture", "--json"]));
    assert_eq!(v["elements"].as_array().unwrap().len(), 6);
    assert_eq!(v["environments"][0]["nodes"][0]["hosts"][0], "C4-0002");

    let out = run(p, &["architecture", "view", "context", "C4-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("title: context view of Shop"));
    assert!(
        out.stdout.contains("C4_0005 -->|\"browses\"| C4_0001"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("C4_0001 -->|\"charges cards\"| C4_0006")
    );

    let out = run(p, &["architecture", "view", "container", "C4-0001"]);
    assert!(
        out.stdout.contains("subgraph C4_0001[\"Shop\"]"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("C4_0002 -->|\"calls [HTTPS]\"| C4_0003")
    );

    let v = json(&run(
        p,
        &["architecture", "view", "deployment", "DEP-0001", "--json"],
    ));
    assert_eq!(v["nodes"].as_array().unwrap().len(), 3);
    assert!(v["mermaid"].as_str().unwrap().contains("Production"));

    let out = run(p, &["architecture", "view", "component", "C4-0001"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("is of a container"), "{}", out.stderr);
}

// verifies: REQ-ARCHITECTURE-0003.S1
#[test]
fn a_broken_architecture_rule_names_the_path_and_ci_reports_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    architecture_project(p);
    commit_all(p, "a shop");
    git(p, &["checkout", "-q", "-b", "feature"]);
    arch_node(
        p,
        "shop.md",
        "C4-0001",
        "system",
        "name: Shop\nrules:\n  - forbid C4-0002 ->* C4-0004\n",
    );
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    assert_eq!(v["new_findings"][0]["code"], "E027");
    assert!(
        v["new_findings"][0]["message"]
            .as_str()
            .unwrap()
            .ends_with("is broken by C4-0002 -> C4-0003 -> C4-0004"),
        "{v}"
    );

    commit_all(p, "forbid it");
    git(p, &["checkout", "-q", "-b", "next"]);
    run(p, &["new", "requirement", "auth", "Something else"]);
    let out = run(p, &["ci", "--base", "feature", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(json(&out)["existing_findings"], 1);
}

// verifies: REQ-MODULES-0001.S1
#[test]
fn architecture_needs_its_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    for args in [
        &["new", "architecture", "system", "Shop"][..],
        &["architecture"][..],
    ] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains("architecture"), "{}", out.stderr);
    }
    assert_eq!(run(p, &["modules", "add", "architecture"]).code, 0);
    assert_eq!(run(p, &["new", "architecture", "system", "Shop"]).code, 0);
    assert!(p.join("oxispec/architecture").is_dir());
}

// verifies: REQ-MODULES-0001.S2
#[test]
fn mcp_offers_the_architecture_tool_with_its_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    architecture_project(p);
    let (is_error, text) = call_tool(p, "spec_architecture", serde_json::json!({}));
    assert!(!is_error, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["elements"].as_array().unwrap().len(), 6);

    let (is_error, text) = call_tool(
        p,
        "spec_architecture",
        serde_json::json!({"view": "container", "id": "C4-0001"}),
    );
    assert!(!is_error, "{text}");
    assert!(text.contains("flowchart LR"), "{text}");

    let (is_error, _) = call_tool(
        p,
        "spec_architecture",
        serde_json::json!({"view": "container"}),
    );
    assert!(is_error);
    let (is_error, _) = call_tool(
        p,
        "spec_architecture",
        serde_json::json!({"view": "--json", "id": "C4-0001"}),
    );
    assert!(is_error);

    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--preset", "minimal"]).code, 0);
    assert_eq!(run(other.path(), &["modules", "add", "mcp"]).code, 0);
    let names = tool_names(&mcp(
        other.path(),
        &[],
        &[
            rpc(
                1,
                "initialize",
                serde_json::json!({"protocolVersion": "2025-06-18"}),
            ),
            rpc(2, "tools/list", serde_json::json!({})),
        ],
    ));
    assert!(!names.contains(&"spec_architecture".to_string()));
}

// spec: REQ-RELEASE-0005
// verifies: REQ-RELEASE-0005.S1
#[test]
fn the_library_dependency_version_matches_the_release_version() {
    let manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).unwrap();
    let want = format!("version = \"={}\"", env!("CARGO_PKG_VERSION"));
    assert!(
        manifest
            .lines()
            .any(|l| l.starts_with("oxispec-core") && l.contains(&want)),
        "`oxispec-core` in [workspace.dependencies] must say {want}"
    );
}

// verifies: REQ-ROBUSTNESS-0002.S1
#[test]
fn new_commands_running_at_once_get_different_ids() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    let handles: Vec<_> = (0..8)
        .map(|n| {
            let p = p.to_path_buf();
            std::thread::spawn(move || {
                for k in 0..4 {
                    let out = run(
                        &p,
                        &["new", "requirement", "race", &format!("writer {n} {k}")],
                    );
                    assert_eq!(out.code, 0, "{}", out.stderr);
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let v = json(&run(p, &["check", "--json"]));
    let duplicates = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"] == "E001")
        .count();
    assert_eq!(duplicates, 0, "{v}");
    assert_eq!(v["nodes"], 32, "{v}");
}

// verifies: REQ-ROBUSTNESS-0001.S2
#[test]
fn a_closed_pipe_ends_the_program_quietly() {
    use std::process::Stdio;
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(["init", "--preset", "standard"])
        .current_dir(dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Like `oxispec init | true`: nobody reads the output.
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
}

// verifies: REQ-ROBUSTNESS-0001.S1
#[test]
fn hostile_files_never_make_a_command_panic() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "none"]).code,
        0
    );
    let h = p.join("specs/h");
    fs::create_dir_all(&h).unwrap();
    let files: &[(&str, &[u8])] = &[
        ("empty.md", b""),
        ("dashes.md", b"---\n"),
        ("nothing.md", b"---\n---\n"),
        ("binary.md", b"\xff\xfe\x00bad"),
        ("nulbyte.md", b"---\nid: REQ-H-0006\ntype: requirement\n---\nNUL \x00 here ### Requirement: x\n"),
        ("bom.md", b"\xef\xbb\xbf---\nid: REQ-H-0002\ntype: requirement\n---\n### Requirement: Bom\nThe system SHALL.\n"),
        ("nested.md", b"---\nid: REQ-H-0004\ntype: requirement\nlinks:\n  satisfies:\n    - a: {b: [c]}\n---\ntext\n"),
        ("self.md", b"---\nid: REQ-H-0005\ntype: requirement\nlinks:\n  supersedes: REQ-H-0005\n  refines: REQ-H-0005\n---\n### Requirement: Self\nThe system SHALL.\n\n#### Scenario: S\n- a\n"),
        ("open.md", b"---\nid: SM-H-0001\ntype: state-machine\n---\n```statemachine\ninitial: a\nstates: [a\n"),
        ("crlf.md", b"---\r\nid: SM-H-0002\r\ntype: state-machine\r\n---\r\n```statemachine\r\ninitial: a\r\nstates: [a, b]\r\ntransitions:\r\n  - {from: a, event: go, to: b}\r\nproperties:\r\n  - never reach b\r\n```\r\n"),
        ("arch.md", b"---\r\nid: C4-H-0001\r\ntype: system\r\n---\r\n```architecture\r\nname: X\r\n```\r\n"),
    ];
    for (name, bytes) in files {
        fs::write(h.join(name), bytes).unwrap();
    }
    let long = format!(
        "---\nid: REQ-H-0003\ntype: requirement\n---\n### Requirement: Long\nThe system SHALL {}.\n",
        "x".repeat(300_000)
    );
    fs::write(h.join("long.md"), long).unwrap();
    commit_all(p, "hostile");

    for args in [
        &["check", "--json"][..],
        &["check", "--changed"],
        &["search", "system"],
        &["trace", "--json"],
        &["coverage", "--json"],
        &["claims", "--json"],
        &["machine", "--json"],
        &["machine", "SM-H-0002", "--tests"],
        &["machine", "SM-H-0002", "--diagram"],
        &["architecture", "--json"],
        &["context", "REQ-H-0002"],
        &["show", "REQ-H-0002"],
        &["history", "REQ-H-0002"],
        &["diff", "HEAD"],
        &["ci", "--base", "HEAD"],
        &["suspect"],
        &["index"],
    ] {
        let out = run(p, args);
        assert!(!out.stderr.contains("panicked"), "{args:?}: {}", out.stderr);
        assert!(
            matches!(out.code, 0 | 1),
            "{args:?} exited {}: {}",
            out.code,
            out.stderr
        );
    }
    // The byte order mark did not hide the node, and CRLF did not hide the machine's problem.
    assert_eq!(run(p, &["show", "REQ-H-0002"]).code, 0);
    let check = run(p, &["check"]);
    assert!(check.stdout.contains("E023"), "{}", check.stdout);
}

// verifies: REQ-LINK-0002.S1
#[test]
fn links_added_at_the_same_time_to_one_file_are_all_kept() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "none"]).code,
        0
    );
    run(p, &["new", "requirement", "race", "Source"]);
    for n in 0..8 {
        run(p, &["new", "requirement", "race", &format!("Target {n}")]);
    }
    let handles: Vec<_> = (2..=9)
        .map(|n| {
            let p = p.to_path_buf();
            std::thread::spawn(move || {
                let to = format!("REQ-RACE-{n:04}");
                let out = run(&p, &["link", "REQ-RACE-0001", "refines", &to]);
                assert_eq!(out.code, 0, "{}", out.stderr);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let v = json(&run(p, &["show", "REQ-RACE-0001", "--json"]));
    let links = v["node"]["links"]["refines"].as_array().unwrap();
    assert_eq!(links.len(), 8, "{v}");
}

// verifies: REQ-AGENTS-0001.S3
#[test]
fn agents_list_names_clients_and_skills_and_bad_client_names_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "claude"]).code,
        0
    );

    let out = run(p, &["agents", "list"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("* claude"), "{}", out.stdout);
    assert!(out.stdout.contains("  cursor"), "{}", out.stdout);
    assert!(out.stdout.contains("oxispec-explore"), "{}", out.stdout);

    let v = json(&run(p, &["agents", "list", "--json"]));
    assert_eq!(v["module_enabled"], true);
    assert_eq!(v["clients"][0]["selected"], true);
    assert!(
        v["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "oxispec-model-architecture" && s["enabled"] == true)
    );

    let out = run(p, &["agents", "update", "--client", "nope"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("unknown client `nope`"),
        "{}",
        out.stderr
    );
    let out = run(p, &["agents", "check", "--client", "nope"]);
    assert_eq!(out.code, 2);

    // A skill edited by hand is reported, and a dry run writes nothing.
    let skill = p.join(".claude/skills/oxispec-explore/SKILL.md");
    fs::write(&skill, "my own text\n").unwrap();
    let out = run(p, &["agents", "check", "--json"]);
    assert_eq!(out.code, 1);
    let v = json(&out);
    assert_eq!(v["ok"], false);
    assert!(
        v["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["state"] == "edited")
    );
    let out = run(p, &["agents", "update", "--dry-run", "--force"]);
    assert!(out.stdout.contains("would write"), "{}", out.stdout);
    assert_eq!(fs::read_to_string(&skill).unwrap(), "my own text\n");
}

// verifies: REQ-AGENTS-0001.S2
#[test]
fn init_refuses_unknown_clients_and_none_combined_with_others() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    let out = run(p, &["init", "--preset", "standard", "--agents", "bogus"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("unknown client `bogus`"),
        "{}",
        out.stderr
    );
    let out = run(
        p,
        &["init", "--preset", "standard", "--agents", "none,claude"],
    );
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("none"), "{}", out.stderr);
    assert!(!p.join(".oxispec").exists());
    let out = run(p, &["init", "--preset", "standard", "--agents", "none"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!p.join(".claude").exists());
}

// verifies: REQ-CONTEXT-0002.S2
#[test]
fn a_small_budget_leaves_related_nodes_as_pointers() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "none"]).code,
        0
    );
    for n in 1..=4 {
        run(p, &["new", "requirement", "a", &format!("R{n}")]);
    }
    for n in 2..=4 {
        let to = format!("REQ-A-000{n}");
        assert_eq!(run(p, &["link", "REQ-A-0001", "refines", &to]).code, 0);
    }
    let out = run(p, &["context", "REQ-A-0001", "--budget", "120"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("## Related, not included"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("- REQ-A-0004 (requirement)"),
        "{}",
        out.stdout
    );
    let out = run(p, &["context", "REQ-A-9999"]);
    assert_eq!(out.code, 2);
}

// verifies: REQ-CONNECT-0001.S1
#[test]
fn connect_writes_the_mcp_entry_and_keeps_other_settings() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run(dir.path(), &["init"]).code, 0);
    std::fs::create_dir_all(dir.path().join(".gemini")).unwrap();
    std::fs::write(
        dir.path().join(".gemini/settings.json"),
        r#"{"theme":"dark"}"#,
    )
    .unwrap();

    let dry = run(dir.path(), &["connect", "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert!(dry.stdout.contains("would create .mcp.json"));
    assert!(!dir.path().join(".mcp.json").exists());

    let out = run(dir.path(), &["connect", "--read-only"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let claude = std::fs::read_to_string(dir.path().join(".mcp.json")).unwrap();
    assert!(claude.contains("--read-only"));
    let vscode = std::fs::read_to_string(dir.path().join(".vscode/mcp.json")).unwrap();
    assert!(vscode.contains("\"servers\"") && vscode.contains("stdio"));
    let gemini = std::fs::read_to_string(dir.path().join(".gemini/settings.json")).unwrap();
    assert!(gemini.contains("\"theme\": \"dark\"") && gemini.contains("oxispec"));

    let again = run(dir.path(), &["connect", "--read-only"]);
    assert!(
        again.stdout.contains("unchanged .mcp.json"),
        "{}",
        again.stdout
    );
}

// verifies: REQ-CONNECT-0001.S2
#[test]
fn connect_refuses_unknown_clients_and_files_it_cannot_merge() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run(dir.path(), &["init"]).code, 0);
    let bad = run(dir.path(), &["connect", "vim"]);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("unknown client `vim`"));

    std::fs::write(dir.path().join(".mcp.json"), "{ // mine\n}").unwrap();
    let out = run(dir.path(), &["connect", "claude", "cursor"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("by hand"), "{}", out.stderr);
    // Nothing else was written either.
    assert!(!dir.path().join(".cursor/mcp.json").exists());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".mcp.json")).unwrap(),
        "{ // mine\n}"
    );
}

// verifies: REQ-STATUS-0001.S1
#[test]
fn status_summarizes_the_project_in_text_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);

    let text = run(p, &["status"]);
    assert_eq!(text.code, 0, "{}", text.stderr);
    assert!(text.stdout.contains("3 nodes"), "{}", text.stdout);
    assert!(text.stdout.contains("requirement"), "{}", text.stdout);

    let json = run(p, &["status", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["nodes"], 3);
    assert_eq!(v["types"]["requirement"], 2);

    let outside = tempfile::tempdir().unwrap();
    assert_eq!(run(outside.path(), &["status"]).code, 2);
}

// verifies: REQ-MCP-0007.S1
#[test]
fn mcp_offers_nodes_as_resources_and_a_few_prompts() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let id = {
        let out = run(p, &["new", "requirement", "auth", "Third one"]);
        created_id(&out)
    };
    let uri = format!("oxispec://node/{id}");
    let replies = mcp(
        p,
        &[],
        &[
            rpc(
                1,
                "initialize",
                serde_json::json!({"protocolVersion": "2025-06-18"}),
            ),
            rpc(2, "resources/list", serde_json::json!({})),
            rpc(3, "resources/templates/list", serde_json::json!({})),
            rpc(4, "resources/read", serde_json::json!({"uri": uri})),
            rpc(
                5,
                "resources/read",
                serde_json::json!({"uri": "file:///etc/passwd"}),
            ),
            rpc(
                6,
                "resources/read",
                serde_json::json!({"uri": "oxispec://node/--bad"}),
            ),
            rpc(7, "resources/list", serde_json::json!({"cursor": "x"})),
            rpc(8, "prompts/list", serde_json::json!({})),
            rpc(
                9,
                "prompts/get",
                serde_json::json!({"name": "assess-impact", "arguments": {"id": id}}),
            ),
            rpc(
                10,
                "prompts/get",
                serde_json::json!({"name": "nope", "arguments": {"id": id}}),
            ),
            rpc(
                11,
                "prompts/get",
                serde_json::json!({"name": "assess-impact", "arguments": {"id": "--x"}}),
            ),
        ],
    );
    let by = |n: u64| replies.iter().find(|r| r["id"] == n).unwrap();
    assert!(by(1)["result"]["capabilities"]["resources"].is_object());
    assert!(by(1)["result"]["capabilities"]["prompts"].is_object());
    let listed = by(2)["result"]["resources"].as_array().unwrap();
    assert_eq!(listed.len(), 4);
    assert!(listed.iter().any(|r| r["uri"] == uri.as_str()));
    assert!(by(2)["result"].get("nextCursor").is_none());
    assert_eq!(
        by(3)["result"]["resourceTemplates"][0]["uriTemplate"],
        "oxispec://node/{id}"
    );
    let text = by(4)["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("Third one"), "{text}");
    for n in [5, 6] {
        assert!(by(n).get("error").is_some(), "{}", by(n));
    }
    assert!(by(7).get("error").is_some());
    assert_eq!(by(8)["result"]["prompts"].as_array().unwrap().len(), 3);
    let message = by(9)["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(
        message.contains(&id) && !message.contains("{id}"),
        "{message}"
    );
    assert!(by(10).get("error").is_some());
    assert!(by(11).get("error").is_some());
}

// verifies: REQ-MCP-0008.S1
#[test]
fn a_running_mcp_server_sees_edits_made_after_it_cached_the_graph() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let id = created_id(&run(p, &["new", "requirement", "auth", "Original title"]));

    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .arg("mcp")
        .current_dir(p)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut n = 0;
    let mut ask = |tool: &str, args: serde_json::Value| -> String {
        n += 1;
        let request = rpc(
            n,
            "tools/call",
            serde_json::json!({"name": tool, "arguments": args}),
        );
        writeln!(stdin, "{request}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
        reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    };

    // Files older than the two-second window are what the server keeps in memory.
    std::thread::sleep(std::time::Duration::from_millis(2300));
    assert!(ask("spec_status", serde_json::json!({})).contains("\"nodes\": 4"));
    assert!(ask("spec_get", serde_json::json!({"id": id})).contains("Original title"));
    assert!(ask("spec_get", serde_json::json!({"id": id})).contains("Original title"));
    // The second search reuses the open index and still answers the same.
    for _ in 0..2 {
        assert!(ask("spec_search", serde_json::json!({"query": "Original"})).contains(&id));
    }

    // An edit, and a new file, are seen once the system reports them, which takes
    // a few milliseconds: a call made in that gap still sees the old files.
    let shown: serde_json::Value =
        serde_json::from_str(&run(p, &["show", &id, "--json"]).stdout).unwrap();
    let path = p.join(shown["node"]["path"].as_str().unwrap());
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("Original title", "Edited title")).unwrap();
    assert_eq!(run(p, &["new", "adr", "Another"]).code, 0);
    let mut eventually = |tool: &str, args: serde_json::Value, wanted: &str| {
        for _ in 0..40 {
            if ask(tool, args.clone()).contains(wanted) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("{tool} never showed {wanted}");
    };
    eventually("spec_get", serde_json::json!({"id": id}), "Edited title");
    eventually("spec_status", serde_json::json!({}), "\"nodes\": 5");
    eventually("spec_search", serde_json::json!({"query": "Edited"}), &id);

    drop(stdin);
    assert!(child.wait().unwrap().success());
}

// verifies: REQ-MCP-0007.S2
#[test]
fn mcp_resources_come_in_pages_that_cover_every_node_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let folder = p.join("oxispec/requirements/bulk");
    fs::create_dir_all(&folder).unwrap();
    for n in 1..=530 {
        let id = format!("REQ-BULK-{n:04}");
        fs::write(
            folder.join(format!("{id}.md")),
            format!("---\nid: {id}\ntype: requirement\nstatus: draft\n---\n\n# {id}: Item {n}\n"),
        )
        .unwrap();
    }
    let replies = mcp(
        p,
        &[],
        &[
            rpc(1, "resources/list", serde_json::json!({})),
            rpc(2, "resources/list", serde_json::json!({"cursor": "500"})),
            rpc(3, "resources/list", serde_json::json!({"cursor": "5000"})),
        ],
    );
    let by = |n: u64| replies.iter().find(|r| r["id"] == n).unwrap();
    let first = by(1)["result"]["resources"].as_array().unwrap();
    assert_eq!(first.len(), 500);
    assert_eq!(by(1)["result"]["nextCursor"], "500");
    let second = by(2)["result"]["resources"].as_array().unwrap();
    assert_eq!(second.len(), 30);
    assert!(by(2)["result"].get("nextCursor").is_none());
    let mut uris: Vec<_> = first
        .iter()
        .chain(second)
        .map(|r| r["uri"].clone())
        .collect();
    uris.sort_by_key(|u| u.to_string());
    uris.dedup();
    assert_eq!(uris.len(), 530);
    // A cursor past the end is an empty last page, not an error.
    assert_eq!(by(3)["result"]["resources"].as_array().unwrap().len(), 0);
}

// ---- oxispec serve and oxispec token ----

struct HttpServer {
    child: std::process::Child,
    addr: String,
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_server(p: &Path, extra: &[&str]) -> HttpServer {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(["serve", "--listen", "127.0.0.1:0"])
        .args(extra)
        .current_dir(p)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stderr.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line
        .split("http://")
        .nth(1)
        .and_then(|rest| rest.split("/mcp").next())
        .unwrap_or_else(|| panic!("no address in {line:?}"))
        .to_string();
    HttpServer { child, addr }
}

/// One HTTP/1.1 request. Returns the status and the body.
fn http(
    server: &HttpServer,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(&server.addr).unwrap();
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        request += &format!("Host: {}\r\n", server.addr);
    }
    for (k, v) in headers {
        request += &format!("{k}: {v}\r\n");
    }
    request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
    stream.write_all(request.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    let status = reply.split(' ').nth(1).unwrap().parse().unwrap();
    let body = reply.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

/// A JSON-RPC call to `/mcp` with a token. Returns the status and the parsed answer.
fn mcp_http(
    server: &HttpServer,
    token: &str,
    method: &str,
    params: serde_json::Value,
) -> (u16, serde_json::Value) {
    let auth = format!("Bearer {token}");
    let (status, body) = http(
        server,
        "POST",
        "/mcp",
        &[
            ("Authorization", &auth),
            ("Content-Type", "application/json"),
        ],
        &rpc(1, method, params).to_string(),
    );
    (status, serde_json::from_str(&body).unwrap_or_default())
}

fn make_token(p: &Path, name: &str, types: Option<&str>) -> String {
    let mut args = vec!["token", "add", name];
    if let Some(types) = types {
        args.extend(["--types", types]);
    }
    let out = run(p, &args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    out.stdout.trim().to_string()
}

// verifies: REQ-SERVE-0001.S1
#[test]
fn tokens_are_created_listed_and_revoked_without_keeping_the_secret() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let secret = make_token(p, "ci", None);
    assert!(secret.starts_with("oxs_"));
    make_token(p, "docs", Some("adr,requirement"));
    assert_eq!(run(p, &["token", "add", "ci"]).code, 2, "names are unique");

    let list = run(p, &["token", "list"]).stdout;
    assert!(list.contains("ci  everything"), "{list}");
    assert!(list.contains("docs  only adr, requirement"), "{list}");
    assert!(!list.contains(&secret));

    let file = fs::read_to_string(p.join(".oxispec/server/tokens.json")).unwrap();
    assert!(!file.contains(&secret), "only a hash is kept");
    let ignore = fs::read_to_string(p.join(".oxispec/.gitignore")).unwrap();
    assert!(ignore.lines().any(|l| l == "server/"), "{ignore}");

    assert_eq!(run(p, &["token", "revoke", "ci"]).code, 0);
    assert_eq!(run(p, &["token", "revoke", "ci"]).code, 2);
    assert!(!run(p, &["token", "list"]).stdout.contains("ci  "));
}

// verifies: REQ-SERVE-0002.S1
#[test]
fn serve_refuses_to_start_without_tokens_or_on_an_open_address() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let out = run(p, &["serve", "--listen", "127.0.0.1:0"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("no tokens"), "{}", out.stderr);

    make_token(p, "ci", None);
    let out = run(p, &["serve", "--listen", "0.0.0.0:0"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--behind-tls-proxy"), "{}", out.stderr);
}

// verifies: REQ-SERVE-0003.S1
#[test]
fn the_http_server_needs_a_token_and_answers_the_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let token = make_token(p, "ci", None);
    let server = start_server(p, &[]);

    assert_eq!(http(&server, "GET", "/health", &[], "").0, 200);
    assert_eq!(http(&server, "GET", "/elsewhere", &[], "").0, 404);
    assert_eq!(http(&server, "GET", "/mcp", &[], "").0, 405);
    let body = rpc(1, "ping", serde_json::json!({})).to_string();
    assert_eq!(http(&server, "POST", "/mcp", &[], &body).0, 401, "no token");
    let wrong = [("Authorization", "Bearer oxs_wrong")];
    assert_eq!(http(&server, "POST", "/mcp", &wrong, &body).0, 401);
    let rebinding = [
        ("Host", "evil.example"),
        ("Authorization", &format!("Bearer {token}")),
    ];
    assert_eq!(http(&server, "POST", "/mcp", &rebinding, &body).0, 403);

    let (status, reply) = mcp_http(&server, &token, "initialize", serde_json::json!({}));
    assert_eq!(status, 200);
    assert_eq!(reply["result"]["serverInfo"]["name"], "oxispec");

    let (_, tools) = mcp_http(&server, &token, "tools/list", serde_json::json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"spec_check") && names.contains(&"spec_get"));
    assert!(
        !names.contains(&"spec_propose_change"),
        "the server is read-only"
    );

    let (_, got) = mcp_http(
        &server,
        &token,
        "tools/call",
        serde_json::json!({"name": "spec_get", "arguments": {"id": "REQ-AUTH-0001"}}),
    );
    assert!(
        got["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Admin session timeout")
    );

    // A notification gets no body, and a batch is refused.
    let auth = format!("Bearer {token}");
    let headers = [("Authorization", auth.as_str())];
    let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(http(&server, "POST", "/mcp", &headers, note).0, 202);
    let (_, batch) = http(&server, "POST", "/mcp", &headers, "[]");
    assert!(batch.contains("batches are not supported"), "{batch}");
    let big = "x".repeat(1024 * 1024 + 10);
    assert_eq!(http(&server, "POST", "/mcp", &headers, &big).0, 413);
}

/// A `GET` to the JSON API with a token. Returns the status and the parsed body.
fn api_get(server: &HttpServer, token: &str, path: &str) -> (u16, serde_json::Value) {
    let auth = format!("Bearer {token}");
    let (status, body) = http(server, "GET", path, &[("Authorization", &auth)], "");
    (status, serde_json::from_str(&body).unwrap_or_default())
}

// verifies: REQ-SERVE-0005.S1
#[test]
fn the_json_api_answers_the_tree_a_node_a_search_and_the_structure() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
    let token = make_token(p, "web", None);
    let server = start_server(p, &[]);

    let (status, tree) = api_get(&server, &token, "/api/v1/tree");
    assert_eq!(status, 200, "{tree}");
    let nodes = tree["nodes"].as_array().unwrap();
    let ids: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["ADR-0001", "REQ-AUTH-0001", "REQ-AUTH-0002"]);
    let first = &nodes[1];
    assert_eq!(first["type"], "requirement");
    assert_eq!(first["title"], "Admin session timeout");
    assert!(first["status"].is_string() && first["path"].as_str().unwrap().ends_with(".md"));

    let (status, node) = api_get(&server, &token, "/api/v1/nodes/ADR-0001");
    assert_eq!(status, 200, "{node}");
    assert_eq!(node["node"]["id"], "ADR-0001");
    assert_eq!(node["incoming"][0]["id"], "REQ-AUTH-0001");
    assert!(node["text"].as_str().unwrap().contains("Use Postgres"));

    let (status, found) = api_get(
        &server,
        &token,
        "/api/v1/search?q=Admin%20session&type=requirement&limit=5",
    );
    assert_eq!(status, 200, "{found}");
    let hits = found["hits"].as_array().unwrap();
    assert_eq!(hits[0]["id"], "REQ-AUTH-0001", "{found}");
    assert!(hits.len() <= 5);
    let (_, plus) = api_get(&server, &token, "/api/v1/search?q=Admin+session");
    assert_eq!(plus["hits"][0]["id"], "REQ-AUTH-0001", "{plus}");

    let (status, structure) = api_get(&server, &token, "/api/v1/structure");
    assert_eq!(status, 200, "{structure}");
    assert!(structure.is_object() && !structure.as_object().unwrap().is_empty());
}

// verifies: REQ-SERVE-0007.S1
#[test]
fn the_structure_has_the_areas_with_their_counts_and_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(
        run(p, &["new", "requirement", "billing", "Invoice"]).code,
        0
    );
    // Billing is implemented and verified; of auth only the first requirement is.
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(
        p.join("src/lib.rs"),
        "// spec: REQ-AUTH-0001\nfn expire() {}\n// spec: REQ-BILLING-0001\nfn invoice() {}\n",
    )
    .unwrap();
    std::fs::create_dir_all(p.join("tests")).unwrap();
    std::fs::write(
        p.join("tests/it.rs"),
        "// verifies: REQ-AUTH-0001.S1\n#[test]\nfn a() {}\n// verifies: REQ-BILLING-0001.S1\n#[test]\nfn b() {}\n",
    )
    .unwrap();
    let token = make_token(p, "web", None);
    let server = start_server(p, &[]);

    let (status, structure) = api_get(&server, &token, "/api/v1/structure");
    assert_eq!(status, 200, "{structure}");
    // What `spec_status` says is still there.
    assert_eq!(structure["requirements"], 3, "{structure}");
    let areas = structure["areas"].as_array().unwrap();
    let names: Vec<&str> = areas.iter().map(|a| a["area"].as_str().unwrap()).collect();
    assert_eq!(names, ["auth", "billing"], "{structure}");
    let auth = &areas[0];
    assert!(
        auth["folder"].as_str().unwrap().ends_with("/auth"),
        "{auth}"
    );
    assert_eq!(auth["requirements"], 2);
    assert_eq!(auth["implemented"], 1);
    assert_eq!(auth["scenarios"], 2);
    assert_eq!(auth["verified"], 1);
    assert_eq!(auth["code"], serde_json::json!(["src/lib.rs"]));
    assert_eq!(auth["tests"], serde_json::json!(["tests/it.rs"]));
    let billing = &areas[1];
    assert_eq!(billing["requirements"], 1);
    assert_eq!(billing["implemented"], 1);
    assert_eq!(billing["scenarios"], 1);
    assert_eq!(billing["verified"], 1);
}

// verifies: REQ-SERVE-0007.S2
#[test]
fn the_structure_has_no_areas_without_the_tests_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(run(p, &["modules", "remove", "tests"]).code, 0);
    let token = make_token(p, "web", None);
    let server = start_server(p, &[]);

    let (status, structure) = api_get(&server, &token, "/api/v1/structure");
    assert_eq!(status, 200, "{structure}");
    assert_eq!(structure["requirements"], 2, "{structure}");
    assert!(structure.get("areas").is_none(), "{structure}");
}

// verifies: REQ-SERVE-0008.S1
#[test]
fn the_tree_names_the_languages_of_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let plain = make_token(p, "web", None);
    let server = start_server(p, &[]);
    let (_, tree) = api_get(&server, &plain, "/api/v1/tree");
    assert_eq!(tree["languages"], serde_json::json!(["en"]), "{tree}");
    drop(server);

    let config = p.join(".oxispec/config.yaml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("search:\n  document_languages: [en, de]\n  query_languages: [de, ja]\n");
    std::fs::write(&config, text).unwrap();
    let limited = make_token(p, "adrs", Some("adr"));
    let server = start_server(p, &[]);
    for token in [&plain, &limited] {
        let (status, tree) = api_get(&server, token, "/api/v1/tree");
        assert_eq!(status, 200, "{tree}");
        assert_eq!(
            tree["languages"],
            serde_json::json!(["en", "de", "ja"]),
            "{tree}"
        );
    }
}

// verifies: REQ-SERVE-0009.S1
#[test]
fn the_tree_names_the_project_and_its_revision() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("billing-docs");
    std::fs::create_dir(&p).unwrap();
    let p = p.as_path();
    project_with_two_requirements_and_an_adr(p);
    let token = make_token(p, "web", None);
    let server = start_server(p, &[]);
    let (status, tree) = api_get(&server, &token, "/api/v1/tree");
    assert_eq!(status, 200, "{tree}");
    assert_eq!(tree["project"]["name"], "billing-docs", "{tree}");
    assert!(tree["project"]["revision"].is_null(), "{tree}");
    drop(server);

    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(p)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "commit",
        "-q",
        "-m",
        "first",
    ]);
    let short = git(&["rev-parse", "--short", "HEAD"]);
    let server = start_server(p, &[]);
    let (_, tree) = api_get(&server, &token, "/api/v1/tree");
    assert_eq!(tree["project"]["name"], "billing-docs", "{tree}");
    assert_eq!(tree["project"]["revision"], short.trim(), "{tree}");
}

// verifies: REQ-SERVE-0005.S2
#[test]
fn the_json_api_answers_bad_requests_and_accepts_only_get() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let token = make_token(p, "web", None);
    let server = start_server(p, &[]);

    let (status, _) = api_get(&server, &token, "/api/v1/nodes/REQ-NOPE-0001");
    assert_eq!(status, 404);
    for path in [
        "/api/v1/elsewhere",
        "/api/v1/nodes",
        "/api/v1/nodes/a/b",
        "/api/v1/nodes/%zz",
        "/api/v2/tree",
    ] {
        assert_eq!(api_get(&server, &token, path).0, 404, "{path}");
    }
    let (status, body) = api_get(&server, &token, "/api/v1/search");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("`q`"), "{body}");
    let (status, body) = api_get(&server, &token, "/api/v1/search?q=a&limit=many");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("limit"), "{body}");

    let auth = format!("Bearer {token}");
    let headers = [("Authorization", auth.as_str())];
    for method in ["POST", "PUT", "DELETE"] {
        let (status, _) = http(&server, method, "/api/v1/tree", &headers, "{}");
        assert_eq!(status, 405, "{method}");
    }
}

// verifies: REQ-SERVE-0006.S1
#[test]
fn the_json_api_needs_a_token_and_is_audited_without_the_words_searched() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let good = make_token(p, "web", None);
    let gone = make_token(p, "old", None);
    let server = start_server(p, &[]);
    assert_eq!(api_get(&server, &gone, "/api/v1/tree").0, 200);
    assert_eq!(run(p, &["token", "revoke", "old"]).code, 0);

    // No token, a wrong one and a revoked one are all refused, also on a route that does not exist.
    for path in ["/api/v1/tree", "/api/v1/elsewhere"] {
        assert_eq!(http(&server, "GET", path, &[], "").0, 401, "{path}");
        assert_eq!(api_get(&server, "oxs_wrong", path).0, 401, "{path}");
        assert_eq!(api_get(&server, &gone, path).0, 401, "{path}");
    }
    let rebinding = [
        ("Host", "evil.example"),
        ("Authorization", &format!("Bearer {good}")),
    ];
    assert_eq!(http(&server, "GET", "/api/v1/tree", &rebinding, "").0, 403);

    assert_eq!(
        api_get(&server, &good, "/api/v1/nodes/REQ-AUTH-0001").0,
        200
    );
    assert_eq!(
        api_get(&server, &good, "/api/v1/search?q=confidentialwords").0,
        200
    );
    assert_eq!(
        api_get(&server, &good, "/api/v1/nodes/REQ-NOPE-0001").0,
        404
    );

    let log = fs::read_to_string(p.join(".oxispec/server/audit.jsonl")).unwrap();
    let entries: Vec<serde_json::Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let by = |route: &str, outcome: &str| {
        entries
            .iter()
            .filter(|e| e["route"] == route && e["outcome"] == outcome)
            .count()
    };
    assert_eq!(by("tree", "ok"), 1, "{log}");
    assert_eq!(by("search", "ok"), 1, "{log}");
    assert_eq!(by("nodes", "ok"), 1, "{log}");
    assert_eq!(by("nodes", "denied"), 1, "{log}");
    let read = entries
        .iter()
        .find(|e| e["route"] == "nodes" && e["outcome"] == "ok")
        .unwrap();
    assert_eq!(
        (read["principal"].as_str(), read["node"].as_str()),
        (Some("web"), Some("REQ-AUTH-0001"))
    );
    assert!(
        entries.iter().any(|e| e["outcome"] == "unauthenticated"),
        "{log}"
    );
    assert!(
        !log.contains("confidentialwords") && !log.contains(&good),
        "{log}"
    );
}

// verifies: REQ-SERVE-0006.S2
#[test]
fn a_limited_token_sees_through_the_json_api_only_what_it_may_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
    let adr_only = make_token(p, "adr-only", Some("adr"));
    let server = start_server(p, &[]);

    let (_, tree) = api_get(&server, &adr_only, "/api/v1/tree");
    let ids: Vec<&str> = tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["ADR-0001"], "{tree}");

    // A hidden node and one that is not there are answered alike.
    let (status, hidden) = api_get(&server, &adr_only, "/api/v1/nodes/REQ-AUTH-0001");
    let (missing_status, missing) = api_get(&server, &adr_only, "/api/v1/nodes/REQ-NOPE-0001");
    assert_eq!((status, &hidden), (404, &missing));
    assert_eq!(missing_status, 404);
    // The whole-project counts are not offered.
    assert_eq!(api_get(&server, &adr_only, "/api/v1/structure").0, 404);

    // The link from a hidden requirement shows as a stub; nothing of it leaks.
    let (status, adr) = api_get(&server, &adr_only, "/api/v1/nodes/ADR-0001");
    assert_eq!(status, 200, "{adr}");
    assert_eq!(adr["incoming"][0]["id"], "[restricted node]", "{adr}");
    assert!(adr.get("trace").is_none(), "{adr}");
    let text = adr.to_string();
    assert!(
        !text.contains("REQ-AUTH-0001") && !text.contains("Admin session"),
        "{text}"
    );

    // Search is narrowed in the index: no hidden hits, no counts of the whole index.
    let (_, none) = api_get(&server, &adr_only, "/api/v1/search?q=session");
    assert_eq!(none["hits"].as_array().unwrap().len(), 0, "{none}");
    assert!(none.get("index").is_none(), "{none}");
    let (_, some) = api_get(&server, &adr_only, "/api/v1/search?q=Postgres");
    assert_eq!(some["hits"][0]["id"], "ADR-0001", "{some}");
    let (status, other) = api_get(
        &server,
        &adr_only,
        "/api/v1/search?q=session&type=requirement",
    );
    assert_eq!(status, 200);
    assert_eq!(other["hits"].as_array().unwrap().len(), 0, "{other}");
}

// verifies: REQ-SERVE-0004.S1
#[test]
fn a_limited_token_sees_only_its_types_and_nothing_that_reveals_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
    let adr_only = make_token(p, "adr-only", Some("adr"));
    let req_only = make_token(p, "req-only", Some("requirement"));
    let server = start_server(p, &[]);
    let call = |token: &str, name: &str, args: serde_json::Value| -> (bool, String) {
        let (_, reply) = mcp_http(
            &server,
            token,
            "tools/call",
            serde_json::json!({"name": name, "arguments": args}),
        );
        match reply["result"]["content"][0]["text"].as_str() {
            Some(text) => (reply["result"]["isError"] == true, text.to_string()),
            None => (
                true,
                reply["error"]["message"].as_str().unwrap_or("").to_string(),
            ),
        }
    };

    // Only two tools are offered, and the others look like they do not exist.
    let (_, tools) = mcp_http(&server, &adr_only, "tools/list", serde_json::json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["spec_search", "spec_get"]);
    let (failed, text) = call(&adr_only, "spec_check", serde_json::json!({}));
    assert!(failed && text.contains("unknown tool"), "{text}");
    let (failed, _) = call(&adr_only, "spec_status", serde_json::json!({}));
    assert!(failed);

    // Search is narrowed in the index: no hidden hits, and no counts of the whole index.
    let (_, hits) = call(
        &adr_only,
        "spec_search",
        serde_json::json!({"query": "session"}),
    );
    let hits: serde_json::Value = serde_json::from_str(&hits).unwrap();
    assert_eq!(hits["hits"].as_array().unwrap().len(), 0, "{hits}");
    assert!(hits.get("index").is_none(), "{hits}");
    let (_, hits) = call(
        &adr_only,
        "spec_search",
        serde_json::json!({"query": "Postgres"}),
    );
    assert!(hits.contains("ADR-0001"));
    // Asking for a type it may not see finds nothing, not an error that confirms the type exists.
    let (failed, hits) = call(
        &adr_only,
        "spec_search",
        serde_json::json!({"query": "session", "type": "requirement"}),
    );
    assert!(
        !failed && hits.contains("\"hits\": []") || hits.contains("\"hits\":[]"),
        "{hits}"
    );
    let (_, hits) = call(
        &req_only,
        "spec_search",
        serde_json::json!({"query": "Postgres"}),
    );
    assert!(!hits.contains("ADR-0001"), "{hits}");

    // A hidden node answers like one that does not exist.
    let (failed, text) = call(
        &adr_only,
        "spec_get",
        serde_json::json!({"id": "REQ-AUTH-0001"}),
    );
    let (_, missing) = call(
        &adr_only,
        "spec_get",
        serde_json::json!({"id": "REQ-NOPE-0001"}),
    );
    assert!(failed);
    assert_eq!(
        text.replace("REQ-AUTH-0001", "X"),
        missing.replace("REQ-NOPE-0001", "X")
    );

    // Links to hidden nodes show as stubs, in both directions.
    let (_, adr) = call(&adr_only, "spec_get", serde_json::json!({"id": "ADR-0001"}));
    assert!(adr.contains("[restricted node]"), "{adr}");
    assert!(
        !adr.contains("REQ-AUTH-0001") && !adr.contains("Admin session"),
        "{adr}"
    );
    let (_, req) = call(
        &req_only,
        "spec_get",
        serde_json::json!({"id": "REQ-AUTH-0001"}),
    );
    assert!(req.contains("[restricted node]"), "{req}");
    assert!(!req.contains("\"ADR-0001\""), "{req}");

    // Resources follow the same rule.
    let (_, listed) = mcp_http(&server, &adr_only, "resources/list", serde_json::json!({}));
    let uris: Vec<&str> = listed["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert_eq!(uris, ["oxispec://node/ADR-0001"]);
    let (_, read) = mcp_http(
        &server,
        &adr_only,
        "resources/read",
        serde_json::json!({"uri": "oxispec://node/REQ-AUTH-0001"}),
    );
    assert!(
        read["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no node with id"),
        "{read}"
    );
}

// verifies: REQ-SERVE-0003.S2
#[test]
fn a_revoked_token_stops_working_and_every_request_is_audited() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let token = make_token(p, "ci", None);
    let limited = make_token(p, "docs", Some("adr"));
    let server = start_server(p, &[]);

    let ask = |token: &str, name: &str, args: serde_json::Value| {
        mcp_http(
            &server,
            token,
            "tools/call",
            serde_json::json!({"name": name, "arguments": args}),
        )
    };
    ask(
        &token,
        "spec_get",
        serde_json::json!({"id": "REQ-AUTH-0001"}),
    );
    ask(
        &token,
        "spec_search",
        serde_json::json!({"query": "secretword"}),
    );
    ask(&limited, "spec_check", serde_json::json!({}));
    assert_eq!(
        mcp_http(&server, "oxs_nope", "ping", serde_json::json!({})).0,
        401
    );

    assert_eq!(run(p, &["token", "revoke", "ci"]).code, 0);
    assert_eq!(
        mcp_http(&server, &token, "ping", serde_json::json!({})).0,
        401
    );
    assert_eq!(
        mcp_http(&server, &limited, "ping", serde_json::json!({})).0,
        200
    );

    let log = fs::read_to_string(p.join(".oxispec/server/audit.jsonl")).unwrap();
    let entries: Vec<serde_json::Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let find = |principal: &str, tool: &str| {
        entries
            .iter()
            .find(|e| e["principal"] == principal && e["tool"] == tool)
            .unwrap_or_else(|| panic!("no entry for {principal} {tool}: {log}"))
            .clone()
    };
    assert_eq!(find("ci", "spec_get")["node"], "REQ-AUTH-0001");
    assert_eq!(find("ci", "spec_get")["outcome"], "ok");
    assert_eq!(find("docs", "spec_check")["outcome"], "denied");
    assert!(
        entries
            .iter()
            .any(|e| e["outcome"] == "unauthenticated" && e["principal"].is_null())
    );
    assert!(!log.contains("secretword"), "search words are not recorded");
    assert!(
        !log.contains(&token) && !log.contains(&limited),
        "no secrets in the log"
    );
}

// verifies: REQ-CONNECT-0002.S1
#[test]
fn connect_can_point_clients_at_a_running_server_without_writing_a_token() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let url = "https://specs.example.com/mcp";
    let out = run(p, &["connect", "claude", "copilot", "--url", url]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("OXISPEC_TOKEN"), "{}", out.stderr);

    let claude = fs::read_to_string(p.join(".mcp.json")).unwrap();
    assert!(claude.contains(url) && claude.contains("Bearer ${OXISPEC_TOKEN}"));
    assert!(!claude.contains("\"command\""));
    let vscode = fs::read_to_string(p.join(".vscode/mcp.json")).unwrap();
    assert!(vscode.contains("${input:oxispec-token}") && vscode.contains("promptString"));

    // Again changes nothing; a local entry can take its place.
    assert!(
        run(p, &["connect", "claude", "--url", url])
            .stdout
            .contains("unchanged")
    );
    assert_eq!(run(p, &["connect", "claude"]).code, 0);
    assert!(
        fs::read_to_string(p.join(".mcp.json"))
            .unwrap()
            .contains("\"command\"")
    );

    // A URL that carries a secret, or plain http to another machine, is not accepted quietly.
    let bad = run(p, &["connect", "claude", "--url", "https://u:pw@host/mcp"]);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("user or password"), "{}", bad.stderr);
    let open = run(
        p,
        &["connect", "cursor", "--url", "http://specs.example.com/mcp"],
    );
    assert_eq!(open.code, 0);
    assert!(open.stderr.contains("unencrypted"), "{}", open.stderr);
    let both = run(p, &["connect", "--url", url, "--read-only"]);
    assert_eq!(both.code, 2);
}

const LIGHT_ADR: &str = "formats:\n  adr: light\nprofiles:\n  light:\n    type: adr\n    description: A short ADR with an owner\n    sections: [Context, Decision]\n    optional: [Consequences]\n    fields: [owner]\n    statuses: [proposed, accepted]\n";

fn project_with_light_adrs(p: &Path) {
    let out = run(p, &["init", "--preset", "standard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}{LIGHT_ADR}")).unwrap();
}

// verifies: REQ-FORMAT-PROFILES-0001.S1
#[test]
fn a_profile_shapes_new_and_check_enforces_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_light_adrs(p);

    let out = run(p, &["new", "adr", "Use Postgres"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let file = p.join("oxispec/adr/0001-use-postgres.md");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("owner: \n") && text.contains("## Consequences"),
        "{text}"
    );

    // The owner is still empty, so the profile is not met.
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("\"E029\""), "{}", out.stdout);

    fs::write(&file, text.replace("owner: \n", "owner: ana\n")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    // Taking a required section away is reported, with the node.
    fs::write(
        &file,
        fs::read_to_string(&file)
            .unwrap()
            .replace("## Decision\n", ""),
    )
    .unwrap();
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("\"E028\"") && out.stdout.contains("ADR-0001"));
}

// verifies: REQ-TYPES-0001.S3
#[test]
fn the_help_of_new_and_formats_list_name_every_known_type() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_light_adrs(p);

    let help = run(p, &["new", "--help"]);
    assert_eq!(help.code, 0, "{}", help.stderr);
    for ty in oxispec_core::node::KNOWN_TYPES {
        assert!(help.stdout.contains(ty), "`new --help` does not name {ty}");
    }
    assert!(help.stdout.contains("markdown file you write yourself"));

    let list = run(p, &["formats", "list"]);
    let bare = list
        .stdout
        .lines()
        .find(|l| l.starts_with("Types with no profile"))
        .unwrap_or_else(|| panic!("{}", list.stdout));
    assert!(bare.contains("decision"), "{bare}");
    assert!(
        !bare.contains("user-story") && !bare.contains("test-case"),
        "a type with a profile: {bare}"
    );

    let json = run(p, &["formats", "list", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    let bare: Vec<_> = value["types_without_profile"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.as_str())
        .collect();
    assert!(
        bare.contains(&"decision") && !bare.contains(&"test-case"),
        "{bare:?}"
    );
}

// verifies: REQ-FORMAT-PROFILES-0001.S2
#[test]
fn formats_list_and_show_describe_the_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_light_adrs(p);

    let out = run(p, &["formats", "list"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("default") && out.stdout.contains("shall"));
    let light = out.stdout.lines().find(|l| l.starts_with("light")).unwrap();
    assert!(
        light.contains("project") && light.contains("(in use)"),
        "{light}"
    );

    let out = run(p, &["formats", "list", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(value["schema_version"], 1);
    let chosen: Vec<_> = value["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["chosen"] == true)
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(chosen, ["light"]);

    let out = run(p, &["formats", "show", "light"]);
    assert!(
        out.stdout.contains("section Context (required)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("statuses: proposed, accepted"));
    let out = run(p, &["formats", "show", "nope"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("no profile named `nope`"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-FORMAT-PROFILES-0002.S1
#[test]
fn new_adr_can_pick_a_profile_and_refuses_one_for_another_type() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["init", "--preset", "standard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    // Without a profile in the config, `new adr` writes what it always has.
    let out = run(p, &["new", "adr", "Plain"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let plain = fs::read_to_string(p.join("oxispec/adr/0001-plain.md")).unwrap();
    assert!(plain.contains("status: proposed\n---\n# ADR-0001: Plain\n\n## Context"));

    let out = run(p, &["new", "adr", "Named", "--format", "default"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = run(p, &["new", "adr", "Wrong", "--format", "shall"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("is for requirement nodes"),
        "{}",
        out.stderr
    );
    let out = run(p, &["new", "adr", "Missing", "--format", "nope"]);
    assert_eq!(out.code, 2);
}

// verifies: REQ-FORMAT-PROFILES-0002.S2
#[test]
fn a_config_that_names_an_unknown_profile_fails_check_with_e031() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["init", "--preset", "standard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}formats:\n  adr: nope\n")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E031") && out.stdout.contains(".oxispec/config.yaml"));
}

// verifies: REQ-MCP-0008.S2
#[test]
fn a_running_mcp_server_sees_a_change_to_the_format_profiles() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);

    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .arg("mcp")
        .current_dir(p)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut n = 0;
    let mut ask = |tool: &str| -> String {
        n += 1;
        let request = rpc(
            n,
            "tools/call",
            serde_json::json!({"name": tool, "arguments": {}}),
        );
        writeln!(stdin, "{request}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
        reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    };

    std::thread::sleep(std::time::Duration::from_millis(2300));
    assert!(!ask("spec_check").contains("E029"));
    assert!(!ask("spec_check").contains("E029"));

    // The config is under `.oxispec`, which the watcher otherwise skips.
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}{LIGHT_ADR}")).unwrap();
    let mut applied = false;
    for _ in 0..60 {
        if ask("spec_check").contains("E029") {
            applied = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
    assert!(applied, "the server never applied the new profile");
}

/// A monorepo: a project at the top with a document, and two products with formats of their own
/// that use the same ID.
fn monorepo(p: &Path) {
    for (product, requirement, adr) in [("apps/a", "ears", "madr"), ("apps/b", "gherkin", "nygard")]
    {
        let dir = p.join(product);
        fs::create_dir_all(&dir).unwrap();
        let docs = format!("requirement:{requirement},adr:{adr}");
        assert_eq!(run(&dir, &["onboard", "--docs", &docs]).code, 0);
        assert_eq!(run(&dir, &["new", "requirement", "auth", "Login"]).code, 0);
    }
    assert_eq!(run(p, &["onboard", "--docs", "adr"]).code, 0);
    assert_eq!(run(p, &["new", "adr", "Use a monorepo"]).code, 0);
}

// verifies: REQ-PROJECT-0007.S1
// verifies: REQ-PROJECT-0007.S2
#[test]
fn products_are_left_out_listed_and_checked_with_their_own_config() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    monorepo(p);

    let list = run(p, &["list"]).stdout;
    assert!(
        list.contains("ADR-0001") && !list.contains("REQ-AUTH-0001"),
        "{list}"
    );
    let out = run(p, &["products"]).stdout;
    assert!(out.contains("apps/a") && out.contains("apps/b"), "{out}");
    assert!(
        run(p, &["products", "--json"])
            .stdout
            .contains("\"products\"")
    );

    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("3 nodes checked"), "{}", out.stdout);

    // A requirement of the first product that its EARS profile does not allow.
    let file = p.join("apps/a/oxispec/requirements/auth/login.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("shall", "might")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("apps/a/oxispec/requirements/auth/login.md"),
        "{}",
        out.stdout
    );
}

/// A workspace with a platform and a product that depends on it: `apps/a` satisfies a requirement
/// of `platform`.
fn platform_workspace(p: &Path) {
    assert_eq!(run(p, &["init"]).code, 0);
    for dir in ["platform", "apps/a"] {
        let d = p.join(dir);
        fs::create_dir_all(&d).unwrap();
        assert_eq!(run(&d, &["onboard", "--docs", "requirement"]).code, 0);
    }
    assert_eq!(
        run(
            &p.join("platform"),
            &["new", "requirement", "auth", "Login"]
        )
        .code,
        0
    );
    let app = p.join("apps/a");
    assert_eq!(run(&app, &["new", "requirement", "ui", "Screen"]).code, 0);
    let out = run(
        &app,
        &["link", "REQ-UI-0001", "satisfies", "platform:REQ-AUTH-0001"],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
}

// verifies: REQ-PROJECT-0008.S1
// verifies: REQ-PROJECT-0008.S2
#[test]
fn links_between_products_are_checked_and_traced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    platform_workspace(p);
    let (platform, app) = (p.join("platform"), p.join("apps/a"));
    assert_eq!(run(&app, &["check"]).code, 0);
    assert_eq!(run(p, &["check"]).code, 0);

    let out = run(&platform, &["show", "REQ-AUTH-0001"]);
    assert!(
        out.stdout.contains("linked from other products") && out.stdout.contains("REQ-UI-0001"),
        "{}",
        out.stdout
    );
    assert!(
        run(&platform, &["show", "REQ-AUTH-0001", "--json"])
            .stdout
            .contains("\"dependents\"")
    );

    // The platform's node changes, and the product that depends on it is named.
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(p)
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@e.x")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@e.x")
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    let file = platform.join("oxispec/requirements/auth/login.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("<describe the behavior>", "log the user in"),
    )
    .unwrap();
    let out = run(&platform, &["ci", "--base", "HEAD", "--json"]);
    assert!(
        out.stdout.contains("\"dependents\"") && out.stdout.contains("apps/a"),
        "{}",
        out.stdout
    );

    // A link to a node or a scenario that does not exist is an error in both places.
    for target in ["platform:REQ-AUTH-0009", "platform:REQ-AUTH-0001.S9"] {
        let ui = fs::read_dir(app.join("oxispec/requirements/ui"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let text = fs::read_to_string(&ui).unwrap();
        let broken = text.replace("platform:REQ-AUTH-0001", target);
        fs::write(&ui, &broken).unwrap();
        for at in [&app, &p.to_path_buf()] {
            let out = run(at, &["check"]);
            assert_eq!(out.code, 1, "{target}: {}", out.stdout);
            assert!(
                out.stdout.contains("E002") || out.stdout.contains("E009"),
                "{}",
                out.stdout
            );
        }
        fs::write(&ui, text).unwrap();
    }
    // A namespace that is no project is only an unchecked reference.
    let ui = app.join("oxispec/requirements/ui/screen.md");
    let text = fs::read_to_string(&ui).unwrap();
    fs::write(&ui, text.replace("platform:", "elsewhere:")).unwrap();
    let out = run(&app, &["check", "--verbose"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("I001"), "{}", out.stdout);
}

// verifies: REQ-PROJECT-0008.S3
#[test]
fn a_link_between_products_is_checked_at_a_revision() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    platform_workspace(p);
    git(p, &["init", "-q"]);
    commit_all(p, "base");
    let ui = p.join("apps/a/oxispec/requirements/ui/screen.md");
    let text = fs::read_to_string(&ui).unwrap();
    fs::write(
        &ui,
        text.replace("platform:REQ-AUTH-0001", "platform:REQ-AUTH-0009"),
    )
    .unwrap();
    commit_all(p, "break the link");
    let app = p.join("apps/a");
    let old = run(&app, &["check", "--at", "HEAD~1"]);
    assert_eq!(old.code, 0, "{}", old.stdout);
    let new = run(&app, &["check", "--at", "HEAD"]);
    assert_eq!(new.code, 1, "{}", new.stdout);
    assert!(new.stdout.contains("E002"), "{}", new.stdout);
}

// verifies: REQ-PROJECT-0009.S1
// verifies: REQ-PROJECT-0009.S2
#[test]
fn the_top_project_reads_its_products() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    platform_workspace(p);

    let own = run(p, &["list"]).stdout;
    assert!(own.contains("0 node(s)"), "{own}");
    let one = run(p, &["list", "--product", "apps/a"]).stdout;
    assert!(
        one.contains("REQ-UI-0001") && !one.contains("REQ-AUTH-0001"),
        "{one}"
    );
    let all = run(p, &["list", "--all-products"]).stdout;
    assert!(
        all.contains("platform:REQ-AUTH-0001") && all.contains("apps/a:REQ-UI-0001"),
        "{all}"
    );
    let hits = run(p, &["search", "Login", "--all-products"]).stdout;
    assert!(hits.contains("platform:REQ-AUTH-0001"), "{hits}");
    let none = run(p, &["search", "Login", "--product", "apps/a"]).stdout;
    assert!(none.contains("no matches"), "{none}");
    let out = run(p, &["list", "--product", "elsewhere"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        out.stderr.contains("apps/a") && out.stderr.contains("platform"),
        "{}",
        out.stderr
    );

    // A node or a functionality that one product has is found from the top.
    let shown = run(p, &["show", "REQ-AUTH-0001"]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    assert!(shown.stdout.contains("REQ-AUTH-0001"), "{}", shown.stdout);
    assert!(
        shown.stderr.contains("in product platform"),
        "{}",
        shown.stderr
    );
    let read = run(p, &["read", "auth"]);
    assert_eq!(read.code, 0, "{}", read.stderr);
    assert!(read.stdout.contains("REQ-AUTH-0001"), "{}", read.stdout);

    // Two products with the same ID: the top project does not guess.
    assert_eq!(
        run(
            &p.join("platform"),
            &["new", "requirement", "ui", "Other screen"]
        )
        .code,
        0
    );
    let out = run(p, &["show", "REQ-UI-0001"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        out.stderr.contains("apps/a") && out.stderr.contains("platform"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-SITE-0005.S1
#[test]
fn links_between_products_can_be_followed_on_the_site() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    platform_workspace(p);
    let out = run(p, &["site", "--out", "out"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let app = fs::read_to_string(p.join("out/apps_a/REQ-UI-0001.html")).unwrap();
    assert!(
        app.contains("href=\"../platform/REQ-AUTH-0001.html\""),
        "{app}"
    );
    let node = fs::read_to_string(p.join("out/platform/REQ-AUTH-0001.html")).unwrap();
    assert!(
        node.contains("Used by other products") && node.contains("../apps_a/REQ-UI-0001.html"),
        "{node}"
    );
}

// verifies: REQ-SITE-0004.S1
// verifies: REQ-SITE-0004.S2
#[test]
fn one_site_shows_all_the_products() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    monorepo(p);
    let out = run(p, &["site", "--out", "out"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    for product in ["apps_a", "apps_b", "_project"] {
        assert!(
            p.join("out").join(product).join("index.html").is_file(),
            "{product}"
        );
    }
    let page = fs::read_to_string(p.join("out/apps_a/REQ-AUTH-0001.html")).unwrap();
    assert!(
        page.contains("Product <select") && page.contains("value=\"apps_b\""),
        "{page}"
    );
    let top = fs::read_to_string(p.join("out/index.html")).unwrap();
    assert!(
        top.contains("apps_a/index.html") && top.contains("apps_b/index.html"),
        "{top}"
    );

    let out = run(p, &["site", "--out", "out2", "--releases"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("--releases"), "{}", out.stderr);
}

// verifies: REQ-PROJECT-0006.S1
// verifies: REQ-PROJECT-0006.S2
#[test]
fn onboarding_fixes_the_documents_and_their_formats() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["onboard", "--docs", "requirement:ears,adr:madr,risk"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let cfg = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    for want in ["adrs", "risks", "adr: madr", "requirement: ears", "- risk"] {
        assert!(cfg.contains(want), "{want}: {cfg}");
    }
    assert_eq!(run(p, &["new", "adr", "Use Postgres"]).code, 0);
    let adr = fs::read_to_string(p.join("oxispec/adr/0001-use-postgres.md")).unwrap();
    assert!(adr.contains("## Considered Options"));
    assert_eq!(run(p, &["new", "risk", "Tokens never expire"]).code, 0);
    assert_eq!(run(p, &["modules", "add", "debt"]).code, 0);
    let out = run(p, &["new", "debt", "Retry loop"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        out.stderr.contains("not among the documents"),
        "{}",
        out.stderr
    );
    assert!(run(p, &["onboard", "--show"]).stdout.contains("madr"));

    // Questions: keep the requirement, drop the ADR, keep the risk, add a change set.
    let before = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    for bad in [["--docs", "poem"], ["--docs", "adr:ears"]] {
        let out = run(p, &["onboard", bad[0], bad[1]]);
        assert_eq!(out.code, 2, "{}", out.stdout);
    }
    assert_eq!(
        fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap(),
        before
    );
    let out = run_with_input(p, &["onboard"], &answers());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let cfg = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    assert!(
        cfg.contains("- change") && !cfg.contains("- adr\n") && !cfg.contains("adr: madr"),
        "{cfg}"
    );
}

/// Answers for `onboard`: requirement kept with its format, the ADR dropped, change set added,
/// everything else left as it is.
fn answers() -> String {
    let mut out = String::new();
    for ty in oxispec_core::documents::KINDS.iter().map(|k| k.ty) {
        match ty {
            "requirement" => out.push_str("\n\n"),
            "adr" => out.push_str("n\n"),
            "change" => out.push_str("y\n"),
            _ => out.push('\n'),
        }
    }
    out
}

// verifies: REQ-FORMAT-PROFILES-0004.S1
// verifies: REQ-FORMAT-PROFILES-0004.S2
#[test]
fn a_record_of_work_is_written_in_a_profile() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    let made = |args: &[&str]| {
        let out = run(p, args);
        assert_eq!(out.code, 0, "{args:?}: {}{}", out.stdout, out.stderr);
    };
    made(&["new", "prd", "Checkout", "--format", "one-pager"]);
    made(&["new", "test-plan", "Release", "--format", "ieee-829"]);
    made(&["new", "risk", "Leak", "--format", "treatment-plan"]);
    made(&["new", "debt", "Retry", "--format", "principal-and-interest"]);
    let read = |dir: &str| {
        let d = p.join("oxispec").join(dir);
        let f = fs::read_dir(d).unwrap().next().unwrap().unwrap().path();
        fs::read_to_string(f).unwrap()
    };
    let prd = read("prd");
    assert!(
        prd.contains("## Problem") && !prd.contains("## Overview"),
        "{prd}"
    );
    assert!(read("test-plans").contains("## Features to be tested"));
    let risk = read("risks");
    assert!(
        risk.contains("## Mitigation") && risk.contains("likelihood: medium"),
        "{risk}"
    );
    let debt = read("debt");
    assert!(
        debt.contains("## Principal") && debt.contains("severity: medium"),
        "{debt}"
    );
    let out = run(p, &["new", "risk", "Other", "--format", "one-pager"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("is for prd nodes"), "{}", out.stderr);

    // The config chooses the profile, and the node is held to it.
    let config = p.join(".oxispec/config.yaml");
    let cfg = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{cfg}formats:\n  prd: one-pager\n")).unwrap();
    assert_eq!(run(p, &["check"]).code, 0);
    let file = fs::read_dir(p.join("oxispec/prd"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("## Problem", "## Trouble")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("E028"), "{}", out.stdout);
}

// verifies: REQ-FORMAT-PROFILES-0003.S1
// verifies: REQ-FORMAT-PROFILES-0003.S2
#[test]
fn an_architecture_element_is_written_in_a_profile_and_held_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);

    let out = run(
        p,
        &[
            "new",
            "architecture",
            "container",
            "Api",
            "--format",
            "c4-container",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let file = p.join("oxispec/architecture/0001-api.md");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("## Responsibilities") && text.contains("```architecture\nname: Api"));
    let out = run(
        p,
        &[
            "new",
            "architecture",
            "system",
            "Shop",
            "--format",
            "c4-container",
        ],
    );
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        out.stderr.contains("is for container nodes"),
        "{}",
        out.stderr
    );

    let list = run(p, &["formats", "list"]).stdout;
    assert!(list.contains("c4-environment"), "{list}");

    let config = p.join(".oxispec/config.yaml");
    let cfg = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!("{cfg}formats:\n  container: c4-container\n"),
    )
    .unwrap();
    assert!(!run(p, &["check", "--json"]).stdout.contains("E028"));
    fs::write(&file, text.replace("## Responsibilities", "## Duties")).unwrap();
    let out = run(p, &["check", "--json"]);
    assert!(out.stdout.contains("E028"), "{}", out.stdout);
}

// verifies: REQ-ADR-0004.S1
#[test]
fn the_adr_formats_write_their_templates_and_hold_new_records_to_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);

    for (n, (format, heading)) in [
        ("nygard", "## Consequences"),
        ("madr", "## Considered Options"),
        ("y-statement", "## Statement"),
    ]
    .into_iter()
    .enumerate()
    {
        let out = run(p, &["new", "adr", format, "--format", format]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let file = p.join(format!("oxispec/adr/{:04}-{format}.md", n + 1));
        assert!(
            fs::read_to_string(&file).unwrap().contains(heading),
            "{format}"
        );
    }
    let madr = fs::read_to_string(p.join("oxispec/adr/0002-madr.md")).unwrap();
    assert!(madr.contains("### Confirmation") && madr.contains("## Considered Options"));
    // The date is today's, in the same shape `change status` writes.
    let date = madr.lines().find_map(|l| l.strip_prefix("date: ")).unwrap();
    assert!(
        date.len() == 10 && date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-',
        "{date}"
    );
    assert!(
        fs::read_to_string(p.join("oxispec/adr/0003-y-statement.md"))
            .unwrap()
            .contains("we decided for {option}")
    );

    // Not chosen in the config, so nothing holds these records to a format yet.
    assert_eq!(run(p, &["check"]).code, 0);

    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}formats:\n  adr: madr\n")).unwrap();
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    // The Nygard record has no options or outcome, and the Y-statement has no context.
    assert!(out.stdout.contains("Considered Options"), "{}", out.stdout);

    let out = run(p, &["formats", "show", "madr"]);
    assert!(
        out.stdout.contains("section Decision Outcome (required)"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("statuses: proposed, accepted, rejected, deprecated, superseded")
    );
}

// verifies: REQ-ADR-0003.S1
#[test]
fn a_superseded_decision_is_checked_against_its_successor() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}formats:\n  adr: nygard\n")).unwrap();

    assert_eq!(run(p, &["new", "adr", "Use MySQL"]).code, 0);
    assert_eq!(run(p, &["new", "adr", "Use Postgres"]).code, 0);
    let first = p.join("oxispec/adr/0001-use-mysql.md");
    let second = p.join("oxispec/adr/0002-use-postgres.md");
    for file in [&first, &second] {
        let t = fs::read_to_string(file).unwrap();
        fs::write(file, t.replace("status: proposed", "status: accepted")).unwrap();
    }
    assert_eq!(run(p, &["check"]).code, 0);

    // The successor is in force, so the first record has to say it was superseded.
    assert_eq!(
        run(p, &["link", "ADR-0002", "supersedes", "ADR-0001"]).code,
        0
    );
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "a warning does not fail: {}", out.stdout);
    assert!(
        out.stdout.contains("W012") && out.stdout.contains("ADR-0002"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["check", "--strict"]).code, 1);

    let t = fs::read_to_string(&first).unwrap();
    fs::write(&first, t.replace("status: accepted", "status: superseded")).unwrap();
    let out = run(p, &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    // Without a successor in force, `superseded` is a claim nothing backs.
    let t = fs::read_to_string(&second).unwrap();
    fs::write(&second, t.replace("status: accepted", "status: proposed")).unwrap();
    let out = run(p, &["check"]);
    assert!(out.stdout.contains("W011"), "{}", out.stdout);
}

const OLD_NYGARD: &str = "---\nid: ADR-0001\ntype: adr\nstatus: accepted\ndate: 2026-01-02\n---\n# ADR-0001: Use Postgres\n\n## Context\n\nWe need transactions.\n\n## Decision\n\nWe will use Postgres.\n\n## Consequences\n\nOps must run it.\n";

// verifies: REQ-ADR-0001.S1
#[test]
fn adr_convert_rewrites_a_decision_and_a_second_run_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::write(p.join("oxispec/adr/0001-use-postgres.md"), OLD_NYGARD).unwrap();

    let out = run(p, &["adr", "convert", "--to", "madr", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("would convert"), "{}", out.stdout);
    assert_eq!(
        fs::read_to_string(p.join("oxispec/adr/0001-use-postgres.md")).unwrap(),
        OLD_NYGARD,
        "a dry run writes nothing"
    );

    let out = run(p, &["adr", "convert", "ADR-0001", "--to", "madr"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("Considered Options"), "{}", out.stdout);
    assert!(out.stdout.contains("formats:"), "tells how to choose it");
    let text = fs::read_to_string(p.join("oxispec/adr/0001-use-postgres.md")).unwrap();
    assert!(text.contains("## Context and Problem Statement\n\nWe need transactions."));
    assert!(text.contains("### Consequences\n\nOps must run it."));
    assert!(text.starts_with("---\nid: ADR-0001"));

    let out = run(p, &["adr", "convert", "--to", "madr", "--json"]);
    assert!(out.stdout.contains("\"changed\": false"), "{}", out.stdout);

    // And back: the text of the shared sections returns as it was.
    assert_eq!(run(p, &["adr", "convert", "--to", "nygard"]).code, 0);
    assert_eq!(
        fs::read_to_string(p.join("oxispec/adr/0001-use-postgres.md")).unwrap(),
        OLD_NYGARD
    );
}

// verifies: REQ-ADR-0001.S2
#[test]
fn adr_convert_refuses_what_is_not_an_adr_or_a_format() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::write(p.join("oxispec/adr/0001-use-postgres.md"), OLD_NYGARD).unwrap();
    assert_eq!(run(p, &["new", "requirement", "auth", "Login"]).code, 0);

    let out = run(p, &["adr", "convert", "--to", "nope"]);
    assert_eq!(out.code, 2, "{}", out.stderr);
    assert!(out.stderr.contains("no profile named `nope`"));
    let out = run(p, &["adr", "convert", "REQ-AUTH-0001", "--to", "madr"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("not an ADR"), "{}", out.stderr);
    let out = run(p, &["adr", "convert", "--to", "shall"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("not ADRs"), "{}", out.stderr);
}

const TOOLS_ONE: &str = "# 1. Record architecture decisions\n\nDate: 2016-02-12\n\n## Status\n\nSuperceded by [2. Use Rust](0002-use-rust.md)\n\n## Context\n\nWe need to record decisions.\n\n## Decision\n\nWe will record them.\n\n## Consequences\n\nSee the article.\n";
const TOOLS_TWO: &str = "# 2. Use Rust\n\nDate: 2016-03-01\n\n## Status\n\nAccepted\n\nSupercedes [1. Record architecture decisions](0001-record-architecture-decisions.md)\n\n## Context\n\nSpeed.\n\n## Decision\n\nRust.\n\n## Consequences\n\nSlower builds.\n";

// verifies: REQ-ADR-0002.S1
#[test]
fn import_adr_brings_in_adr_tools_records_that_then_pass_check() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let from = p.join("doc/adr");
    fs::create_dir_all(&from).unwrap();
    fs::write(
        from.join("0001-record-architecture-decisions.md"),
        TOOLS_ONE,
    )
    .unwrap();
    fs::write(from.join("0002-use-rust.md"), TOOLS_TWO).unwrap();
    fs::write(from.join("README.md"), "# Records\n").unwrap();

    let out = run(p, &["import", "adr", "--from", "adr-tools", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("would import"), "{}", out.stdout);
    assert!(
        !p.join("oxispec/adr/0001-record-architecture-decisions.md")
            .exists()
    );

    let out = run(
        p,
        &["import", "adr", "--from", "adr-tools", "--format", "nygard"],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let one =
        fs::read_to_string(p.join("oxispec/adr/0001-record-architecture-decisions.md")).unwrap();
    assert!(one.contains("status: superseded") && one.contains("date: 2016-02-12"));
    let two = fs::read_to_string(p.join("oxispec/adr/0002-use-rust.md")).unwrap();
    assert!(two.contains("supersedes: [ADR-0001]"), "{two}");

    // Chosen in the config, the imported records are held to the format and pass.
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}formats:\n  adr: nygard\n")).unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // The graph has the link, and a second import refuses to overwrite.
    let out = run(p, &["show", "ADR-0002", "--json"]);
    assert!(out.stdout.contains("ADR-0001"), "{}", out.stdout);
    let out = run(p, &["import", "adr", "--from", "adr-tools"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("--offset"), "{}", out.stderr);
    let out = run(
        p,
        &["import", "adr", "--from", "adr-tools", "--offset", "10"],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        p.join("oxispec/adr/0011-record-architecture-decisions.md")
            .exists()
    );
}

// verifies: REQ-ADR-0002.S1
#[test]
fn import_adr_reads_madr_and_log4brains_and_new_link_kinds_are_known() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let madr = p.join("docs/decisions");
    fs::create_dir_all(&madr).unwrap();
    fs::write(
        madr.join("0001-use-markdown.md"),
        "---\nstatus: accepted\ndate: 2024-09-17\ndecision-makers: Ann, Bo\n---\n# Use Markdown\n\n## Context and Problem Statement\n\nWhy?\n\n## Considered Options\n\n* A\n* B\n\n## Decision Outcome\n\nChosen option: \"A\", because simple.\n",
    )
    .unwrap();
    let out = run(p, &["import", "adr", "--from", "madr", "--format", "madr"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = fs::read_to_string(p.join("oxispec/adr/0001-use-markdown.md")).unwrap();
    assert!(text.contains("decision-makers: [Ann, Bo]"), "{text}");

    let brains = p.join("docs/adr");
    fs::create_dir_all(&brains).unwrap();
    fs::write(
        brains.join("20200101-use-redis.md"),
        "# Use Redis\n\n- Status: accepted\n- Date: 2020-01-01\n- Tags: cache\n\n## Context and Problem Statement\n\nSlow reads.\n",
    )
    .unwrap();
    let out = run(
        p,
        &[
            "import",
            "adr",
            "--from",
            "log4brains",
            "--offset",
            "1",
            "--format",
            "madr",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let redis = fs::read_to_string(p.join("oxispec/adr/0002-use-redis.md")).unwrap();
    assert!(redis.contains("- Tags: cache"), "{redis}");

    // `amends` and `clarifies` are links like the others: no warning, and `link` takes them.
    let out = run(p, &["link", "ADR-0002", "amends", "ADR-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = run(p, &["link", "ADR-0002", "clarifies", "ADR-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = run(p, &["check", "--json"]);
    assert!(!out.stdout.contains("W00"), "{}", out.stdout);

    let out = run(p, &["import", "adr", "--from", "nope"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("adr-tools, madr, log4brains"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-DEBT-0003.S1
#[test]
fn debt_is_created_listed_by_severity_and_moved_along() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    assert_eq!(run(p, &["new", "requirement", "api", "Retries"]).code, 0);

    let out = run(
        p,
        &[
            "new",
            "debt",
            "No backoff",
            "--severity",
            "high",
            "--from",
            "REQ-API-0001",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("DEBT-0001"), "{}", out.stdout);
    assert_eq!(
        run(p, &["new", "debt", "Old script", "--severity", "low"]).code,
        0
    );
    let text = fs::read_to_string(p.join("oxispec/debt/0001-no-backoff.md")).unwrap();
    assert!(text.contains("severity: high") && text.contains("arises-from: REQ-API-0001"));

    // A new item has no owner, so check says so; the one without a source says that too.
    let out = run(p, &["check", "--json"]);
    assert!(out.stdout.contains("W013"), "{}", out.stdout);
    assert!(out.stdout.contains("W016"), "{}", out.stdout);

    let out = run(p, &["debt"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let high = out.stdout.find("DEBT-0001").unwrap();
    let low = out.stdout.find("DEBT-0002").unwrap();
    assert!(
        high < low,
        "the more serious item comes first:\n{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("2 still to be paid: 1 high, 1 low"),
        "{}",
        out.stdout
    );

    let out = run(p, &["debt", "status", "DEBT-0001", "resolved"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = fs::read_to_string(p.join("oxispec/debt/0001-no-backoff.md")).unwrap();
    assert!(text.contains("status: resolved"));
    assert!(!text.contains("date: 20") || text.contains(&format!("date: {}", today_utc())));
    let out = run(p, &["debt"]);
    assert!(
        !out.stdout.contains("DEBT-0001"),
        "resolved items are left out"
    );
    let out = run(p, &["debt", "--all", "--json"]);
    assert!(out.stdout.contains("DEBT-0001") && out.stdout.contains("\"live\": false"));
    let out = run(p, &["debt", "--status", "resolved"]);
    assert!(out.stdout.contains("DEBT-0001"), "{}", out.stdout);
}

fn today_utc() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%d"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

// verifies: REQ-DEBT-0001.S1
// verifies: REQ-DEBT-0002.S2
#[test]
fn debt_that_is_late_is_reported_and_bad_input_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::write(
        p.join("oxispec/debt/0001-late.md"),
        "---\nid: DEBT-0001\ntype: debt\nstatus: open\nseverity: critical\nowner: ann\ndate: 2000-01-01\ndue: 2000-06-01\nlinks:\n  arises-from: ADR-0001\n---\n# DEBT-0001: Late\n",
    )
    .unwrap();
    let out = run(p, &["debt"]);
    assert!(
        out.stdout.contains("[overdue]") && out.stdout.contains("[stale]"),
        "{}",
        out.stdout
    );
    let out = run(p, &["check", "--json"]);
    assert!(
        out.stdout.contains("W014") && out.stdout.contains("W015"),
        "{}",
        out.stdout
    );

    for args in [
        vec!["new", "debt", "X", "--severity", "huge"],
        vec!["new", "debt", "X", "--from", "REQ-NOPE-0001"],
        vec!["debt", "--status", "later"],
        vec!["debt", "status", "DEBT-0001", "later"],
        vec!["debt", "status", "DEBT-0009", "open"],
    ] {
        let out = run(p, &args);
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
    }
}

// verifies: REQ-DEBT-0004.S1
#[test]
fn a_release_can_be_held_to_a_limit_on_debt() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    assert_eq!(
        run(p, &["new", "debt", "Hack", "--severity", "critical"]).code,
        0
    );
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!("{text}debt:\n  limits:\n    critical: 0\n"),
    )
    .unwrap();
    commit_all(p, "debt");

    let out = run(p, &["debt"]);
    assert!(
        out.stdout.contains("over the limit: 1 critical"),
        "{}",
        out.stdout
    );
    let out = run(p, &["debt", "--json"]);
    assert!(out.stdout.contains("\"over_limits\""), "{}", out.stdout);
    assert!(out.stdout.contains("critical"), "{}", out.stdout);

    // The release gate sees it too.
    let out = run(p, &["release", "prepare", "0.1.0"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["release", "check", "0.1.0"]);
    assert!(out.stdout.contains("debt-within-limits"), "{}", out.stdout);
    assert_ne!(out.code, 0, "{}", out.stdout);

    assert_eq!(run(p, &["debt", "status", "DEBT-0001", "accepted"]).code, 0);
    let out = run(p, &["release", "check", "0.1.0"]);
    assert!(out.stdout.contains("debt-within-limits"), "{}", out.stdout);
    assert!(
        !out.stdout.contains("1 critical debt items"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-MODULES-0001.S1
// verifies: REQ-MODULES-0001.S2
#[test]
fn debt_needs_its_module_and_an_mcp_client_can_read_the_backlog() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(p, &["init", "--preset", "minimal", "--with", "mcp"]).code,
        0
    );
    let out = run(p, &["debt"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("module `debt`"), "{}", out.stderr);
    let names = debt_tool_names(p);
    assert!(!names.contains(&"spec_debt".to_string()));

    assert_eq!(run(p, &["modules", "add", "debt"]).code, 0);
    assert_eq!(
        run(p, &["new", "debt", "Hack", "--severity", "high"]).code,
        0
    );
    assert!(debt_tool_names(p).contains(&"spec_debt".to_string()));
    let (is_error, text) = call_tool(p, "spec_debt", serde_json::json!({"severity": "high"}));
    assert!(!is_error, "{text}");
    assert!(text.contains("DEBT-0001"), "{text}");
    let (is_error, _) = call_tool(p, "spec_debt", serde_json::json!({"severity": "Huge!"}));
    assert!(is_error);
}

// verifies: REQ-RISK-0006.S1
#[test]
fn the_risk_register_is_an_mcp_tool_when_the_module_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(p, &["init", "--preset", "minimal", "--with", "mcp"]).code,
        0
    );
    assert!(!debt_tool_names(p).contains(&"spec_risks".to_string()));
    assert_eq!(run(p, &["modules", "add", "risks"]).code, 0);
    assert_eq!(
        run(
            p,
            &[
                "new",
                "risk",
                "Guessable ids",
                "--likelihood",
                "high",
                "--impact",
                "high"
            ]
        )
        .code,
        0
    );
    assert!(debt_tool_names(p).contains(&"spec_risks".to_string()));
    let (is_error, text) = call_tool(p, "spec_risks", serde_json::json!({"level": "critical"}));
    assert!(!is_error, "{text}");
    assert!(text.contains("RISK-0001"), "{text}");
    let (is_error, _) = call_tool(p, "spec_risks", serde_json::json!({"level": "Huge!"}));
    assert!(is_error);
}

fn debt_tool_names(p: &Path) -> Vec<String> {
    tool_names(&mcp(
        p,
        &[],
        &[
            rpc(
                1,
                "initialize",
                serde_json::json!({"protocolVersion": "2025-06-18"}),
            ),
            rpc(2, "tools/list", serde_json::json!({})),
        ],
    ))
}

fn choose_requirement_style(p: &Path, style: &str) {
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}formats:\n  requirement: {style}\n")).unwrap();
}

// verifies: REQ-STYLE-0003.S1
#[test]
fn each_requirement_style_writes_a_template_that_passes_its_own_check() {
    for style in ["shall", "ears", "gherkin", "user-story"] {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
        choose_requirement_style(p, style);
        let out = run(p, &["new", "requirement", "auth", "Login"]);
        assert_eq!(out.code, 0, "{style}: {}", out.stderr);
        let out = run(p, &["check"]);
        assert_eq!(out.code, 0, "{style}: {}{}", out.stdout, out.stderr);
        let text = fs::read_to_string(p.join("oxispec/requirements/auth/login.md")).unwrap();
        assert!(text.contains("### Requirement: Login"), "{style}");
        match style {
            "ears" => assert!(
                text.contains("When <trigger>, the <system> shall"),
                "{text}"
            ),
            "user-story" => assert!(text.contains("As a <role>, I want <goal>"), "{text}"),
            "gherkin" => assert!(text.contains("**GIVEN**"), "{text}"),
            _ => assert!(text.contains("The system SHALL"), "{text}"),
        }
        let out = run(p, &["formats", "show", style]);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
}

// verifies: REQ-STYLE-0003.S2
#[test]
fn format_on_new_requirement_overrides_the_config_and_refuses_other_types() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(
        p,
        &[
            "new",
            "requirement",
            "auth",
            "Login",
            "--format",
            "user-story",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = fs::read_to_string(p.join("oxispec/requirements/auth/login.md")).unwrap();
    assert!(text.contains("As a <role>"));
    for bad in ["nygard", "nope"] {
        let out = run(p, &["new", "requirement", "auth", "Other", "--format", bad]);
        assert_eq!(out.code, 2, "{bad}");
    }
}

fn requirement_file(p: &Path, name: &str, body: &str) {
    let dir = p.join("oxispec/requirements/auth");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(format!("{name}.md")),
        format!(
            "---\nid: REQ-AUTH-{}\ntype: requirement\nstatus: draft\n---\n{body}",
            name.to_uppercase()
        ),
    )
    .unwrap();
}

// verifies: REQ-STYLE-0001.S1
#[test]
fn ears_holds_a_requirement_to_one_of_its_patterns() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    requirement_file(
        p,
        "0001",
        "### Requirement: Lock\nIf three passwords fail, then the system shall lock the account.\n\n#### Scenario: Locked {#S1}\n- **WHEN** x\n- **THEN** y\n",
    );
    requirement_file(
        p,
        "0002",
        "### Requirement: Loose\nWhen a user fails to sign in three times the system SHALL lock the account.\n\n#### Scenario: Locked {#S1}\n- **WHEN** x\n- **THEN** y\n",
    );
    // Nothing is chosen yet: only SHALL in capitals counts, as it always did.
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.stdout.matches("E007").count(), 1, "{}", out.stdout);
    assert!(!out.stdout.contains("E033"), "{}", out.stdout);
    choose_requirement_style(p, "ears");
    let out = run(p, &["check", "--json"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(out.stdout.matches("E033").count(), 1, "{}", out.stdout);
    assert!(!out.stdout.contains("E007"), "EARS checks its own `shall`");
    assert!(out.stdout.contains("needs a comma"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-AUTH-0002"), "{}", out.stdout);
}

// verifies: REQ-STYLE-0001.S2
#[test]
fn a_user_story_needs_no_shall_but_still_needs_acceptance_criteria() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    requirement_file(
        p,
        "0001",
        "### Requirement: Export\nAs a user, I want to export my data, so that I can leave.\n\n#### Scenario: Exported {#S1}\n- **WHEN** x\n- **THEN** y\n",
    );
    requirement_file(
        p,
        "0002",
        "### Requirement: Import\nAs a user, I want to import my data.\n",
    );
    // As a SHALL requirement the first has no SHALL.
    let out = run(p, &["check", "--json"]);
    assert!(out.stdout.contains("E007"), "{}", out.stdout);
    choose_requirement_style(p, "user-story");
    let out = run(p, &["check", "--json"]);
    assert!(!out.stdout.contains("E007"), "{}", out.stdout);
    assert_eq!(out.stdout.matches("E033").count(), 1, "{}", out.stdout);
    assert!(out.stdout.contains("so that"), "{}", out.stdout);
    assert!(
        out.stdout.contains("E006"),
        "no acceptance criterion:\n{}",
        out.stdout
    );
}

// verifies: REQ-STYLE-0001.S3
#[test]
fn gherkin_scenarios_in_a_fence_are_covered_and_checked() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "specs-tests"]).code, 0);
    requirement_file(
        p,
        "0001",
        "### Requirement: Login\nThe system SHALL sign a user in.\n\n```gherkin\nScenario: Right password {#S1}\n  Given an account\n  When the password is right\n  Then the user is signed in\nScenario: Wrong password {#S2}\n  Given an account\n  Then nothing happens\n```\n",
    );
    choose_requirement_style(p, "gherkin");
    let out = run(p, &["check", "--json"]);
    // The fence gives two scenarios (no E006), and the second lacks a WHEN.
    assert!(!out.stdout.contains("E006"), "{}", out.stdout);
    assert_eq!(out.stdout.matches("E034").count(), 1, "{}", out.stdout);
    assert!(out.stdout.contains("Wrong password"), "{}", out.stdout);
    // A test can link to the anchor of a scenario in the fence.
    fs::create_dir_all(p.join("specs/tests")).unwrap();
    fs::write(
        p.join("specs/tests/login.md"),
        "---\nid: TC-AUTH-0001\ntype: test-case\nlinks:\n  verifies: REQ-AUTH-0001.S1\n---\n# TC-AUTH-0001: Login works\n",
    )
    .unwrap();
    let out = run(p, &["check", "--json"]);
    assert!(!out.stdout.contains("E009"), "{}", out.stdout);
}

// verifies: REQ-STYLE-0003.S3
#[test]
fn a_custom_profile_can_have_a_style_and_a_bad_style_is_e031() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "minimal"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!("{text}formats:\n  requirement: strict\nprofiles:\n  strict:\n    type: requirement\n    style: ears\n    sections: [Rationale]\n  odd:\n    type: requirement\n    style: haiku\n"),
    )
    .unwrap();
    let out = run(p, &["check", "--json"]);
    assert!(
        out.stdout.contains("E031") && out.stdout.contains("haiku"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["new", "requirement", "auth", "Login"]).code, 0);
    let text = fs::read_to_string(p.join("oxispec/requirements/auth/login.md")).unwrap();
    assert!(
        text.contains("## Rationale") && text.contains("When <trigger>"),
        "{text}"
    );
}

const OPENSPEC_AUTH: &str = "# Auth Specification\n\n## Purpose\nLet people in.\n\n## Requirements\n\n### Requirement: Login\nThe system SHALL sign users in.\n\n#### Scenario: Good password\n- **WHEN** a user gives the right password\n- **THEN** a session starts\n";

fn import_project(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
}

// verifies: REQ-IMPORT-0001.S1
#[test]
fn import_specs_brings_in_openspec_and_lists_what_it_leaves_out() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/auth");
    fs::create_dir_all(&cap).unwrap();
    fs::write(cap.join("spec.md"), OPENSPEC_AUTH).unwrap();
    fs::write(cap.join("design.md"), "# Design\n").unwrap();
    fs::create_dir_all(p.join("openspec/changes/add-2fa")).unwrap();
    fs::create_dir_all(p.join("openspec/changes/archive")).unwrap();

    let out = run(p, &["import", "specs", "--from", "openspec", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("would import"), "{}", out.stdout);
    assert!(!p.join("oxispec/requirements/auth/login.md").exists());

    let out = run(p, &["import", "specs", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("REQ-AUTH-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("design.md"), "{}", out.stdout);
    assert!(out.stdout.contains("add-2fa"), "{}", out.stdout);
    let text = fs::read_to_string(p.join("oxispec/requirements/auth/login.md")).unwrap();
    assert!(text.contains("### Requirement: Login"), "{text}");
    assert!(
        text.contains("#### Scenario: Good password {#S1}"),
        "{text}"
    );
    assert!(text.contains("## Purpose"), "{text}");
    let check = run(p, &["check"]);
    assert_eq!(check.code, 0, "{}{}", check.stdout, check.stderr);

    // The folder is still there, so a second import clashes and writes nothing more.
    let again = run(p, &["import", "specs", "--from", "openspec"]);
    assert_ne!(again.code, 0);
}

// verifies: REQ-IMPORT-0001.S6
#[test]
fn a_spec_with_many_requirements_becomes_a_node_for_each() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/bin");
    fs::create_dir_all(&cap).unwrap();
    fs::write(
        cap.join("spec.md"),
        "# bin Specification\n\n## Purpose\nWhy.\n\n## Requirements\n\n### Requirement: BIN-1 Deleting moves a post to the bin\nThe system SHALL move a deleted post to a bin.\n\n#### Scenario: Delete\n- **WHEN** a post is deleted\n- **THEN** it is in the bin\n\n#### Scenario: Restore\n- **WHEN** it is restored\n- **THEN** it is in the list\n\n### Requirement: BIN-2 The bin is emptied\nThe system SHALL delete for good after 30 days.\n\n#### Scenario: Old\n- **WHEN** 30 days pass\n- **THEN** it is gone\n",
    )
    .unwrap();
    let out = run(p, &["import", "specs", "--from", "openspec", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let ids: Vec<_> = v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, ["REQ-BIN-1", "REQ-BIN-2"]);
    let first =
        fs::read_to_string(p.join("oxispec/requirements/bin/deleting-moves-a-post-to-the-bin.md"))
            .unwrap();
    let second =
        fs::read_to_string(p.join("oxispec/requirements/bin/the-bin-is-emptied.md")).unwrap();
    assert!(first.contains("aliases: [BIN-1]"), "{first}");
    assert!(first.contains("### Requirement: BIN-1 Deleting"), "{first}");
    assert!(first.contains("## Purpose") && !second.contains("## Purpose"));
    assert!(first.contains("{#S2}"), "{first}");
    assert!(second.contains("#### Scenario: Old {#S1}"), "{second}");
    // Each node is one requirement, so a scenario can be linked on its own.
    let show = run(p, &["show", "REQ-BIN-2.S1"]);
    assert_eq!(show.code, 0, "{}{}", show.stdout, show.stderr);
    let check = run(p, &["check"]);
    assert_eq!(check.code, 0, "{}{}", check.stdout, check.stderr);
}

// verifies: REQ-IMPORT-0001.S2
// verifies: REQ-IMPORT-0001.S3
#[test]
fn import_specs_reads_kiro_and_spec_kit_and_marks_what_needs_filling_in() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let kiro = p.join(".kiro/specs/login");
    fs::create_dir_all(&kiro).unwrap();
    fs::write(
        kiro.join("requirements.md"),
        "## Requirements\n\n### Requirement 1\n\n**User Story:** As a user, I want to log in, so that I can work.\n\n#### Acceptance Criteria\n\n1. WHEN a user gives a password THEN the system SHALL start a session\n",
    )
    .unwrap();
    fs::write(kiro.join("tasks.md"), "- [ ] build it\n").unwrap();
    let out = run(p, &["import", "specs", "--from", "kiro"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("REQ-LOGIN-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("tasks.md"), "{}", out.stdout);

    let kit = p.join("kit/001-search");
    fs::create_dir_all(&kit).unwrap();
    fs::write(
        kit.join("spec.md"),
        "## Requirements\n\n- **FR-001**: System MUST rank by title.\n",
    )
    .unwrap();
    let out = run(
        p,
        &[
            "import", "specs", "--from", "speckit", "--dir", "kit", "--json",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["nodes"][0]["id"], "REQ-SEARCH-0001");
    assert!(
        v["nodes"][0]["notes"].to_string().contains("placeholder"),
        "{v}"
    );
    let text = fs::read_to_string(p.join("oxispec/requirements/search/fr-001.md")).unwrap();
    assert!(text.contains("<outcome>"), "{text}");
}

// verifies: REQ-IMPORT-0003.S1
#[test]
fn import_specs_takes_plain_markdown_and_refuses_unknown_sources() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    fs::write(
        p.join("notes.md"),
        "# Notes\n\n## Retry\nFailed jobs are retried.\n",
    )
    .unwrap();
    let out = run(p, &["import", "specs", "--from", "markdown"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("--dir"), "{}", out.stderr);
    let out = run(
        p,
        &["import", "specs", "--from", "markdown", "--dir", "notes.md"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = fs::read_to_string(p.join("oxispec/requirements/notes/retry.md")).unwrap();
    assert!(
        text.contains("The system SHALL satisfy this requirement: Failed jobs are retried."),
        "{text}"
    );
    let out = run(p, &["import", "specs", "--from", "word"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("unknown source"), "{}", out.stderr);
}

// verifies: REQ-IMPORT-0001.S4
// verifies: REQ-IMPORT-0001.S5
#[test]
fn import_specs_reads_a_prd_and_an_openapi_description() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    fs::write(
        p.join("prd.md"),
        "# Checkout\n\n## Overview\nLet shoppers pay.\n\n## Functional requirements\n- FR-1: Shoppers can pay by card\n  - WHEN the card is valid THEN the order is placed\n",
    )
    .unwrap();
    let out = run(p, &["import", "specs", "--from", "prd", "--dir", "prd.md"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text =
        fs::read_to_string(p.join("oxispec/requirements/prd/fr-1-shoppers-can-pay-by-card.md"))
            .unwrap();
    assert!(
        text.contains("### Requirement: FR-1 Shoppers can pay by card"),
        "{text}"
    );
    assert!(text.contains("**THEN** the order is placed"), "{text}");

    fs::write(
        p.join("api.json"),
        "{\"openapi\":\"3.0.0\",\"info\":{\"title\":\"Shop\"},\"paths\":{\"/orders\":{\"post\":{\"tags\":[\"orders\"],\"summary\":\"Place an order\",\"responses\":{\"201\":{\"description\":\"Created\"}}}}}}",
    )
    .unwrap();
    let out = run(
        p,
        &["import", "specs", "--from", "openapi", "--dir", "api.json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = fs::read_to_string(p.join("oxispec/requirements/orders/post-orders.md")).unwrap();
    assert!(text.contains("### Requirement: POST /orders"), "{text}");
    assert!(text.contains("responds with 201: Created"), "{text}");
    let out = run(
        p,
        &[
            "import", "plan", "start", "--from", "openapi", "--dir", "api.json",
        ],
    );
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("no plan"), "{}", out.stderr);
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-PRD-0001.S1
#[test]
fn a_prd_is_written_as_nodes_and_read_as_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(p, &["new", "prd", "Checkout"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("PRD-0001"), "{}", out.stdout);
    assert_eq!(
        run(p, &["new", "requirement", "pay", "Pay by card"]).code,
        0
    );
    let out = run(p, &["link", "REQ-PAY-0001", "refines", "PRD-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(run(p, &["check"]).code, 0);
    let out = run(p, &["docs", "prd", "PRD-0001", "--out", "prd.md"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let doc = fs::read_to_string(p.join("prd.md")).unwrap();
    assert!(doc.contains("## Non-goals"), "{doc}");
    assert!(doc.contains("### REQ-PAY-0001: "), "{doc}");
    let out = run(p, &["docs", "prd", "REQ-PAY-0001"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("not a prd"), "{}", out.stderr);
}

// verifies: REQ-API-0002.S1
#[test]
fn openapi_is_made_from_requirements_and_a_file_is_compared_with_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    fs::write(
        p.join("api.json"),
        "{\"openapi\":\"3.0.0\",\"info\":{\"title\":\"Shop\"},\"paths\":{\"/orders/{id}\":{\"get\":{\"tags\":[\"orders\"],\"summary\":\"Fetch an order\",\"responses\":{\"200\":{\"description\":\"The order\"},\"404\":{\"description\":\"No such order\"}}}}}}",
    )
    .unwrap();
    let out = run(
        p,
        &["import", "specs", "--from", "openapi", "--dir", "api.json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(
        p,
        &["docs", "openapi", "--title", "Shop", "--out", "made.yaml"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let made = fs::read_to_string(p.join("made.yaml")).unwrap();
    assert!(made.contains("\"/orders/{id}\":"), "{made}");
    assert!(made.contains("\"404\":"), "{made}");
    let out = run(p, &["docs", "openapi", "--against", "api.json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("agree on 1 operation"),
        "{}",
        out.stdout
    );
    fs::write(
        p.join("other.json"),
        "{\"openapi\":\"3.0.0\",\"paths\":{\"/health\":{\"get\":{\"responses\":{\"200\":{}}}}}}",
    )
    .unwrap();
    let out = run(p, &["docs", "openapi", "--against", "other.json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("only in the requirements: GET /orders/{id}"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("GET /health"), "{}", out.stdout);
}

// verifies: REQ-RISK-0003.S1
#[test]
fn risks_are_registered_listed_and_accepted_by_a_person() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(
        p,
        &[
            "new",
            "risk",
            "Tokens never expire",
            "--likelihood",
            "high",
            "--impact",
            "high",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("RISK-0001"), "{}", out.stdout);
    let out = run(p, &["risks"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("critical"), "{}", out.stdout);
    assert!(
        out.stdout.contains("holds a release back"),
        "{}",
        out.stdout
    );
    let out = run(p, &["risks", "--json"]);
    assert!(
        out.stdout.contains("\"level\": \"critical\""),
        "{}",
        out.stdout
    );
    let out = run(
        p,
        &["risks", "status", "RISK-0001", "accepted", "--by", "Dana"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = fs::read_to_string(
        p.join("oxispec/risks").join(
            fs::read_dir(p.join("oxispec/risks"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .file_name(),
        ),
    )
    .unwrap();
    assert!(text.contains("approved_by: \"Dana\""), "{text}");
    let out = run(p, &["risks"]);
    assert!(out.stdout.contains("no risks"), "{}", out.stdout);
    let out = run(p, &["risks", "status", "RISK-0001", "later"]);
    assert_ne!(out.code, 0);
    let out = run(p, &["new", "risk", "x", "--impact", "huge"]);
    assert_ne!(out.code, 0);
}

// verifies: REQ-TESTPLAN-0002.S1
#[test]
fn a_test_plan_is_read_against_the_tests() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    assert_eq!(
        run(p, &["new", "requirement", "pay", "Pay by card"]).code,
        0
    );
    let out = run(p, &["new", "test-plan", "Checkout"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("TP-0001"), "{}", out.stdout);
    let out = run(p, &["link", "TP-0001", "covers", "REQ-PAY-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["test-plan"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("REQ-PAY-0001"), "{}", out.stdout);
    assert!(
        out.stdout.contains("not verified: REQ-PAY-0001.S1"),
        "{}",
        out.stdout
    );
    // A draft plan has no gaps that fail a strict run; an approved one does.
    assert_eq!(run(p, &["test-plan", "--strict"]).code, 0);
    let file = fs::read_dir(p.join("oxispec/test-plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("status: draft", "status: approved")).unwrap();
    assert_eq!(run(p, &["test-plan", "--strict"]).code, 1);
    let out = run(p, &["test-plan", "--json"]);
    assert!(out.stdout.contains("\"gaps\": true"), "{}", out.stdout);
    let out = run(p, &["test-plan", "REQ-PAY-0001"]);
    assert_ne!(out.code, 0);
}

// verifies: REQ-API-0005.S1
// verifies: REQ-API-0005.S2
#[test]
fn an_operation_card_and_a_running_service_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let api = "{\"openapi\":\"3.0.0\",\"info\":{\"title\":\"Shop\"},\"paths\":{\"/orders/{id}\":{\"get\":{\"tags\":[\"orders\"],\"summary\":\"Fetch an order\",\"responses\":{\"200\":{\"description\":\"The order\"},\"404\":{\"description\":\"No such order\"}}}}}}";
    fs::write(p.join("api.json"), api).unwrap();
    let out = run(
        p,
        &["import", "specs", "--from", "openapi", "--dir", "api.json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(run(p, &["new", "prd", "Shop"]).code, 0);
    assert_eq!(
        run(p, &["link", "REQ-ORDERS-0001", "refines", "PRD-0001"]).code,
        0
    );
    assert_eq!(
        run(
            p,
            &[
                "new",
                "risk",
                "Order ids can be guessed",
                "--from",
                "REQ-ORDERS-0001"
            ]
        )
        .code,
        0
    );
    let out = run(p, &["api", "show", "GET /orders/{id}"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    for want in [
        "PRD: PRD-0001",
        "risks: RISK-0001",
        "responds 404: No such order",
        "REQ-ORDERS-0001.S1: no test",
    ] {
        assert!(out.stdout.contains(want), "{want} in {}", out.stdout);
    }
    let out = run(p, &["api", "show", "REQ-ORDERS-0001", "--json"]);
    assert!(
        out.stdout.contains("\"call\": \"GET /orders/{id}\""),
        "{}",
        out.stdout
    );
    let out = run(p, &["api", "show", "DELETE /nothing"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("no operation matches"),
        "{}",
        out.stderr
    );

    // A running service, with the body sent in chunks as some frameworks do.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let handle = std::thread::spawn(move || {
        for request in server.incoming_requests().take(3) {
            let response = match request.url() {
                "/docs" => tiny_http::Response::from_string(api).boxed(),
                "/chunked" => tiny_http::Response::new(
                    tiny_http::StatusCode(200),
                    vec![],
                    std::io::Cursor::new(api.as_bytes().to_vec()),
                    None,
                    None,
                )
                .boxed(),
                _ => tiny_http::Response::from_string("no")
                    .with_status_code(404)
                    .boxed(),
            };
            let _ = request.respond(response);
        }
    });
    for path in ["docs", "chunked"] {
        let out = run(
            p,
            &[
                "docs",
                "openapi",
                "--against",
                &format!("http://127.0.0.1:{port}/{path}"),
            ],
        );
        assert_eq!(out.code, 0, "{path}: {}{}", out.stdout, out.stderr);
        assert!(
            out.stdout.contains("agree on 1 operation"),
            "{}",
            out.stdout
        );
    }
    let out = run(
        p,
        &[
            "docs",
            "openapi",
            "--against",
            &format!("http://127.0.0.1:{port}/missing"),
        ],
    );
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("404"), "{}", out.stderr);
    handle.join().unwrap();
    let out = run(
        p,
        &["docs", "openapi", "--against", "https://example.com/docs"],
    );
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("https is not supported"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-TRACE-0004.S1
#[test]
fn the_languages_of_the_scan_are_chosen_at_init_and_listed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(
        p,
        &["init", "--preset", "specs-tests", "--languages", "cobol"],
    );
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("unknown language `cobol`"),
        "{}",
        out.stderr
    );
    let out = run(
        p,
        &[
            "init",
            "--preset",
            "specs-tests",
            "--languages",
            "rust,python",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let config = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    assert!(config.contains("languages"), "{config}");

    let out = run(p, &["languages"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let rust = out.stdout.lines().find(|l| l.starts_with("rust")).unwrap();
    assert!(rust.contains("yes") && rust.contains("grammar"), "{rust}");
    let go = out.stdout.lines().find(|l| l.starts_with("go ")).unwrap();
    assert!(go.contains("no"), "{go}");
    assert!(
        out.stdout.contains("only the languages marked yes"),
        "{}",
        out.stdout
    );
    let out = run(p, &["languages", "--json"]);
    assert!(out.stdout.contains("\"limited\": true"), "{}", out.stdout);

    // Only the chosen languages are scanned.
    assert_eq!(run(p, &["new", "requirement", "a", "Thing"]).code, 0);
    fs::write(p.join("a.py"), "# spec: REQ-A-0001\n").unwrap();
    fs::write(p.join("a.go"), "// spec: REQ-A-0001\n").unwrap();
    let out = run(p, &["trace"]);
    assert!(out.stdout.contains("a.py"), "{}", out.stdout);
    assert!(!out.stdout.contains("a.go"), "{}", out.stdout);

    // A project may add a language by naming its extension and leader.
    let config = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!(
            "{}\n  comments:\n    zig:\n      extensions: [zig]\n      leaders: [\"//\"]\n",
            config.replace(
                "  languages:\n  - rust\n  - python\n",
                "  languages:\n  - rust\n  - python\n  - zig"
            )
        ),
    )
    .unwrap();
    fs::write(p.join("a.zig"), "// spec: REQ-A-0001\n").unwrap();
    let out = run(p, &["trace"]);
    assert!(out.stdout.contains("a.zig"), "{}{}", out.stdout, out.stderr);
}

// verifies: REQ-MCP-0005.S1
#[test]
fn the_operations_are_searched_through_an_mcp_tool() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let api = "{\"openapi\":\"3.0.0\",\"info\":{\"title\":\"Shop\"},\"paths\":{\"/orders/{id}\":{\"get\":{\"tags\":[\"orders\"],\"summary\":\"Fetch an order\",\"responses\":{\"200\":{\"description\":\"The order\"}}}},\"/payments\":{\"post\":{\"tags\":[\"payments\"],\"summary\":\"Charge a card\",\"responses\":{\"402\":{\"description\":\"The card is declined\"}}}}}}";
    fs::write(p.join("api.json"), api).unwrap();
    assert_eq!(
        run(
            p,
            &["import", "specs", "--from", "openapi", "--dir", "api.json"]
        )
        .code,
        0
    );
    assert!(debt_tool_names(p).contains(&"spec_api_search".to_string()));
    let (is_error, text) = call_tool(
        p,
        "spec_api_search",
        serde_json::json!({"query": "charge a card"}),
    );
    assert!(is_error && text.contains("oxispec api index"), "{text}");
    assert_eq!(run(p, &["api", "index"]).code, 0);
    let (is_error, text) = call_tool(
        p,
        "spec_api_search",
        serde_json::json!({"query": "charge a card", "top": 1}),
    );
    assert!(!is_error, "{text}");
    let found: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(found["hits"][0]["call"], "POST /payments", "{text}");
}

// verifies: REQ-MCP-0005.S2
#[test]
fn a_limited_token_is_not_offered_the_operation_search() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let adr_only = make_token(p, "adr-only", Some("adr"));
    let server = start_server(p, &[]);
    let (_, tools) = mcp_http(&server, &adr_only, "tools/list", serde_json::json!({}));
    assert!(!tools.to_string().contains("spec_api_search"), "{tools}");
    let (_, reply) = mcp_http(
        &server,
        &adr_only,
        "tools/call",
        serde_json::json!({"name": "spec_api_search", "arguments": {"query": "orders"}}),
    );
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("unknown tool"),
        "{reply}"
    );
}

// verifies: REQ-APIINDEX-0004.S1
// verifies: REQ-APIINDEX-0004.S2
#[test]
fn the_operations_are_indexed_and_found_with_the_built_in_embedder_and_a_service() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let api = "{\"openapi\":\"3.0.0\",\"info\":{\"title\":\"Shop\"},\"paths\":{\"/orders/{id}\":{\"get\":{\"tags\":[\"orders\"],\"summary\":\"Fetch an order\",\"responses\":{\"200\":{\"description\":\"The order\"}}}},\"/payments\":{\"post\":{\"tags\":[\"payments\"],\"summary\":\"Charge a card\",\"responses\":{\"402\":{\"description\":\"The card is declined\"}}}},\"/health\":{\"get\":{\"tags\":[\"ops\"],\"summary\":\"Report that the service is up\",\"responses\":{\"200\":{\"description\":\"Up\"}}}}}}";
    fs::write(p.join("api.json"), api).unwrap();
    assert_eq!(
        run(
            p,
            &["import", "specs", "--from", "openapi", "--dir", "api.json"]
        )
        .code,
        0
    );
    let out = run(p, &["api", "search", "fetch an order"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("no index yet"), "{}", out.stderr);

    let out = run(p, &["api", "index", "--openapi", "api.json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("3 added"), "{}", out.stdout);
    let out = run(p, &["api", "index"]);
    assert!(
        out.stdout.contains("3 unchanged") || out.stdout.contains("3 updated"),
        "{}",
        out.stdout
    );
    let out = run(p, &["api", "search", "charge a card", "--top", "1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("POST /payments"), "{}", out.stdout);
    let out = run(p, &["api", "search", "is the service up", "--json"]);
    assert!(
        out.stdout.contains("\"call\": \"GET /health\""),
        "{}",
        out.stdout
    );

    // A service that embeds text: three words are counted, so a query is
    // nearest the operation that talks about the same one.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let handle = std::thread::spawn(move || {
        for mut request in server.incoming_requests().take(2) {
            let mut body = String::new();
            std::io::Read::read_to_string(request.as_reader(), &mut body).unwrap();
            let value: serde_json::Value = serde_json::from_str(&body).unwrap();
            let rows: Vec<serde_json::Value> = value["input"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let t = t.as_str().unwrap().to_lowercase();
                    let count = |w: &str| t.matches(w).count() as f64 + 0.01;
                    serde_json::json!({"index": i, "embedding": [count("order"), count("card"), count("service")]})
                })
                .collect();
            let answer = serde_json::json!({"data": rows}).to_string();
            let _ = request.respond(tiny_http::Response::from_string(answer));
        }
    });
    let config = fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap();
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{config}api_index:\n  embedder:\n    url: http://127.0.0.1:{port}/v1/embeddings\n    model: counter\n"),
    )
    .unwrap();
    let out = run(p, &["api", "search", "card"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("run `oxispec api index` again"),
        "{}",
        out.stderr
    );
    let out = run(p, &["api", "index"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("3 added"), "{}", out.stdout);
    let out = run(p, &["api", "search", "card", "--top", "1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("POST /payments"), "{}", out.stdout);
    handle.join().unwrap();

    // A service that is not there is a clear error.
    let out = run(p, &["api", "search", "card"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("the embedder"), "{}", out.stderr);
}

fn project_with_a_standard(p: &Path, standard: &str) {
    git(p, &["init", "-q"]);
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    assert_eq!(
        run(p, &["new", "requirement", "dose", "Limit the dose"]).code,
        0
    );
    let file = p.join("oxispec/requirements/dose/limit-the-dose.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("status: draft", "status: accepted")).unwrap();
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}compliance:\n{standard}")).unwrap();
}

// verifies: REQ-COMPLIANCE-0002.S1
// verifies: REQ-COMPLIANCE-0002.S2
#[test]
fn a_standard_asks_for_tests_and_sign_offs_until_they_exist() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_standard(p, "  standard: iec-62304\n  level: A\n");

    let out = run(p, &["check"]);
    assert_ne!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("E035"), "{}", out.stdout);
    assert!(out.stdout.contains("E036"), "{}", out.stdout);
    let out = run(p, &["compliance"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("GAP"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-DOSE-0001"), "{}", out.stdout);

    // A test case that verifies a scenario, and a sign-off, meet the level.
    fs::create_dir_all(p.join("specs/tests")).unwrap();
    fs::write(
        p.join("specs/tests/dose.md"),
        "---\nid: TC-DOSE-0001\ntype: test-case\nlinks:\n  verifies:\n    - REQ-DOSE-0001.S1\n---\n# Dose test\n",
    )
    .unwrap();
    let file = p.join("oxispec/requirements/dose/limit-the-dose.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "status: accepted\n",
            "status: accepted\napproved_by: Ann Lee\napproved_on: \"2026-10-28\"\n",
        ),
    )
    .unwrap();
    let out = run(p, &["compliance", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("\"met\": true"), "{}", out.stdout);
    let out = run(p, &["check"]);
    assert!(
        !out.stdout.contains("E035") && !out.stdout.contains("E036"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-COMPLIANCE-0001.S1
#[test]
fn compliance_lists_standards_and_a_higher_level_asks_for_more() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["compliance", "standards"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    for name in ["iec-62304", "iso-26262", "do-178c"] {
        assert!(out.stdout.contains(name), "{}", out.stdout);
    }

    project_with_a_standard(p, "  standard: do-178c\n  level: A\n");
    let out = run(p, &["compliance", "--json"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("requirement-allocated"),
        "{}",
        out.stdout
    );

    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("level: A", "level: Z")).unwrap();
    let out = run(p, &["check"]);
    assert!(out.stdout.contains("E037"), "{}", out.stdout);
}

// verifies: REQ-COMPLIANCE-0004.S1
#[test]
fn a_release_is_held_until_the_compliance_rules_are_met() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_standard(p, "  standard: iec-62304\n  level: A\n");
    commit_all(p, "dose");
    let out = run(p, &["release", "prepare", "0.1.0"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["release", "check", "0.1.0"]);
    assert!(out.stdout.contains("compliance-met"), "{}", out.stdout);
    assert_ne!(out.code, 0, "{}", out.stdout);
}

fn openspec_with_a_change(p: &Path) {
    let write = |rel: &str, text: &str| {
        let f = p.join(rel);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    };
    write("openspec/specs/auth/spec.md", OPENSPEC_AUTH);
    write(
        "openspec/specs/auth/design.md",
        "# Design\n\nUse sessions.\n",
    );
    write(
        "openspec/changes/add-2fa/proposal.md",
        "## Why\nPasswords leak.\n\n## What Changes\n- a second step\n\n## Impact\n- auth\n",
    );
    write("openspec/changes/add-2fa/tasks.md", "- [ ] build\n");
    write(
        "openspec/changes/add-2fa/specs/auth/spec.md",
        "## MODIFIED Requirements\n### Requirement: Login\nThe system SHALL sign in with a code.\n",
    );
}

// verifies: REQ-IMPORT-0002.S1
// verifies: REQ-IMPORT-0002.S2
// verifies: REQ-IMPORT-0002.S3
#[test]
fn an_import_plan_is_looked_at_changed_and_only_then_applied() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    openspec_with_a_change(p);

    let out = run(p, &["import", "apply"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("import plan"), "{}", out.stderr);

    let out = run(
        p,
        &["import", "plan", "start", "--from", "openspec", "--json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let kinds: Vec<_> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["requirement", "change", "change"]);
    assert!(p.join(".oxispec/import-plan.json").is_file());
    assert_ne!(
        run(p, &["import", "plan", "start", "--from", "openspec"]).code,
        0,
        "a plan that exists is not replaced"
    );

    // The design notes of the spec are better as a decision.
    let out = run(p, &["import", "plan", "set", "2", "--kind", "adr"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["import", "plan", "show", "2", "--draft"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("type: adr"), "{}", out.stdout);
    assert!(out.stdout.contains("Use sessions."), "{}", out.stdout);
    let out = run(p, &["import", "plan", "show", "3", "--draft"]);
    assert!(out.stdout.contains("- REQ-AUTH-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("## Tasks"), "{}", out.stdout);

    let out = run(p, &["import", "plan", "set", "3", "--kind", "bogus"]);
    assert_ne!(out.code, 0);
    let out = run(p, &["import", "apply", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("would write"), "{}", out.stdout);
    assert!(!p.join("oxispec/requirements/auth/login.md").exists());
    assert!(p.join(".oxispec/import-plan.json").is_file());

    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(!p.join(".oxispec/import-plan.json").exists());
    assert!(p.join("oxispec/requirements/auth/login.md").is_file());
    let change = fs::read_dir(p.join("oxispec/changes"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(change).unwrap();
    assert!(text.contains("status: draft"), "{text}");
    assert!(text.contains("## Why\n\nPasswords leak."), "{text}");
    assert!(p.join("oxispec/adr").read_dir().unwrap().count() == 1);
    let check = run(p, &["check"]);
    assert!(!check.stdout.contains("E002"), "{}", check.stdout);
}

// verifies: REQ-IMPORT-0001.S8
#[test]
fn a_requirement_keeps_the_id_its_source_gave_it_as_an_alias() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let spec = |req: &[(&str, &str)]| {
        let mut t = String::from("# S\n\n## Requirements\n\n");
        for (title, text) in req {
            t.push_str(&format!(
                "### Requirement: {title}\n{text}\n\n#### Scenario: A\n- **WHEN** a\n- **THEN** b\n\n"
            ));
        }
        t
    };
    // Two capabilities share the prefix ANAL; ANAL-2 is claimed twice; one requirement has no ID.
    for (cap, body) in [
        (
            "analytics",
            spec(&[
                ("ANAL-1 Counts views", "The system SHALL count views."),
                ("Shows a chart", "The system SHALL draw a chart."),
                ("ANAL-2 Exports", "The system SHALL export."),
            ]),
        ),
        (
            "analytics-import",
            spec(&[("ANAL-2 Imports", "The system SHALL import.")]),
        ),
    ] {
        let d = p.join("openspec/specs").join(cap);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("spec.md"), body).unwrap();
    }
    let out = run(p, &["import", "specs", "--from", "openspec", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let nodes = v["nodes"].as_array().unwrap();
    let ids: Vec<_> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
    // The unnumbered requirement takes a number nobody asked for, and the second ANAL-2 the next free one.
    assert_eq!(
        ids,
        ["REQ-ANAL-1", "REQ-ANAL-0001", "REQ-ANAL-2", "REQ-ANAL-0002"],
        "{ids:?}"
    );
    assert!(
        nodes[3]["notes"].to_string().contains("is taken"),
        "{}",
        nodes[3]
    );
    assert_eq!(nodes[0]["aliases"][0], "ANAL-1");
    assert_eq!(run(p, &["check"]).code, 0);
    let out = run(p, &["show", "ANAL-2"]);
    assert!(out.stdout.contains("REQ-ANAL-2"), "{}", out.stdout);
    let out = run(p, &["list", "--domain", "anal"]);
    assert!(out.stdout.contains("4 node(s)"), "{}", out.stdout);
}

// verifies: REQ-IMPORT-0001.S9
#[test]
fn domains_in_the_config_choose_the_domain_of_an_import() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let write = |rel: &str, text: &str| {
        let f = p.join(rel);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    };
    let block = |title: &str| {
        format!(
            "### Requirement: {title}\nThe system SHALL work.\n\n#### Scenario: A\n- **WHEN** a\n- **THEN** b\n\n"
        )
    };
    write(
        "openspec/specs/analytics-and-reports/spec.md",
        &format!("# S\n\n## Requirements\n\n{}", block("Shows a chart")),
    );
    write(
        "openspec/specs/carousels/spec.md",
        &format!("# S\n\n## Requirements\n\n{}", block("CAR-1 Slides")),
    );
    write("openspec/changes/tweak/proposal.md", "## Why\nBetter.\n");
    write(
        "openspec/changes/tweak/specs/analytics-and-reports/spec.md",
        "## MODIFIED Requirements\n### Requirement: Shows a chart\nThe system SHALL draw it.\n",
    );
    let config = p.join(".oxispec/config.yaml");
    let before = fs::read_to_string(&config).unwrap();
    // A domain that is not letters and digits is refused.
    fs::write(
        &config,
        format!("{before}domains:\n  carousels: \"1 bad\"\n"),
    )
    .unwrap();
    let out = run(p, &["import", "plan", "start", "--from", "openspec"]);
    assert_ne!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        format!("{}{}", out.stdout, out.stderr).contains("domains"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    fs::write(
        &config,
        format!("{before}domains:\n  analytics-and-reports: REPORTS\n  CAR: slides\n"),
    )
    .unwrap();
    let out = run(p, &["import", "plan", "start", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        p.join("oxispec/requirements/reports/shows-a-chart.md")
            .is_file(),
        "{}",
        out.stdout
    );
    let out = run(p, &["list", "--type", "requirement"]);
    assert!(out.stdout.contains("REQ-REPORTS-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-SLIDES-1"), "{}", out.stdout);
    assert!(!out.stdout.contains("REQ-CAR"), "{}", out.stdout);
    let out = run(p, &["show", "CAR-1"]);
    assert!(out.stdout.contains("REQ-SLIDES-1"), "{}", out.stdout);
    // The delta found the requirement by its title, in the folder the domain gave.
    let change = fs::read_dir(p.join("oxispec/changes"))
        .unwrap()
        .flatten()
        .map(|e| fs::read_to_string(e.path()).unwrap())
        .next()
        .unwrap();
    assert!(change.contains("- REQ-REPORTS-0001"), "{change}");
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-IMPORT-0001.S10
#[test]
fn a_spec_name_with_hyphens_keeps_them_in_its_folder_and_ids() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/account-and-profile");
    fs::create_dir_all(&cap).unwrap();
    fs::write(
        cap.join("spec.md"),
        "# Account\n\n## Requirements\n\n### Requirement: Edit the name\nThe system SHALL let the admin edit the name.\n\n#### Scenario: Saved\n- **WHEN** a\n- **THEN** b\n",
    )
    .unwrap();
    let out = run(p, &["import", "plan", "start", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        p.join("oxispec/requirements/account-and-profile/edit-the-name.md")
            .is_file(),
        "{}",
        out.stdout
    );
    let out = run(p, &["list", "--type", "requirement"]);
    assert!(
        out.stdout.contains("REQ-ACCOUNT-AND-PROFILE-0001"),
        "{}",
        out.stdout
    );
    // The domain filter, a new requirement and the check all work with the hyphens.
    let out = run(
        p,
        &[
            "list",
            "--type",
            "requirement",
            "--domain",
            "account-and-profile",
        ],
    );
    assert!(
        out.stdout.contains("REQ-ACCOUNT-AND-PROFILE-0001"),
        "{}",
        out.stdout
    );
    let out = run(
        p,
        &[
            "new",
            "requirement",
            "ACCOUNT-AND-PROFILE",
            "Change the photo",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("REQ-ACCOUNT-AND-PROFILE-0002"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-IMPORT-0002.S6
#[test]
fn a_change_set_links_the_requirement_a_delta_names_by_its_source_id() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/bin");
    fs::create_dir_all(&cap).unwrap();
    fs::write(
        cap.join("spec.md"),
        "# bin\n\n## Requirements\n\n### Requirement: BIN-1 Deleting\nThe system SHALL bin.\n\n#### Scenario: A\n- **WHEN** a\n- **THEN** b\n",
    )
    .unwrap();
    let change = p.join("openspec/changes/keep-longer");
    fs::create_dir_all(change.join("specs/bin")).unwrap();
    fs::write(
        change.join("proposal.md"),
        "## Why\nLonger.\n\n## What Changes\n- 60 days\n",
    )
    .unwrap();
    fs::write(
        change.join("specs/bin/spec.md"),
        "## MODIFIED Requirements\n### Requirement: BIN-1 Deleting is kept longer\nThe system SHALL bin for 60 days.\n",
    )
    .unwrap();
    let out = run(p, &["import", "plan", "start", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let changes: Vec<_> = fs::read_dir(p.join("oxispec/changes")).unwrap().collect();
    let text = fs::read_to_string(changes[0].as_ref().unwrap().path()).unwrap();
    assert!(text.contains("- REQ-BIN-1"), "{text}");
}

// verifies: REQ-IMPORT-0002.S4
#[test]
fn a_plan_leaves_out_the_specs_that_import_specs_has_written() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    openspec_with_a_change(p);
    let out = run(p, &["import", "specs", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("import plan start"),
        "the hint for an open change points to the plan: {}",
        out.stdout
    );
    let out = run(
        p,
        &["import", "plan", "start", "--from", "openspec", "--json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let kinds: Vec<_> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["skip", "change", "change"]);
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

// verifies: REQ-IMPORT-0002.S7
#[test]
fn archived_changes_become_merged_change_sets_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    openspec_with_a_change(p);
    let write = |rel: &str, text: &str| {
        let f = p.join(rel);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    };
    write(
        "openspec/changes/archive/2025-03-04-add-sso/proposal.md",
        "## Why\nOne login.\n\n## What Changes\n- single sign-on\n",
    );
    write(
        "openspec/changes/archive/2025-03-04-add-sso/specs/auth/spec.md",
        "## MODIFIED Requirements\n### Requirement: Login\nThe system SHALL sign in with SSO.\n",
    );
    write(
        "openspec/changes/archive/old-idea/proposal.md",
        "## Why\nA while ago.\n",
    );
    let start = |extra: &[&str]| {
        let mut args = vec!["import", "plan", "start", "--from", "openspec", "--force"];
        args.extend_from_slice(extra);
        args.push("--json");
        let out = run(p, &args);
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                format!(
                    "{} {}",
                    i["kind"].as_str().unwrap(),
                    i["title"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        start(&[]),
        [
            "requirement auth",
            "change Auth",
            "change Add 2fa",
            "skip Archived changes"
        ]
    );
    assert_eq!(
        start(&["--include-archive"]),
        [
            "requirement auth",
            "change Auth",
            "change Add 2fa",
            "change Add sso",
            "change Old idea"
        ]
    );
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(run(p, &["check"]).code, 0, "{}", run(p, &["check"]).stdout);
    let shown = |title: &str| {
        let out = run(p, &["list", "--type", "change", "--json"]);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        let id = v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["title"].as_str().is_some_and(|t| t.contains(title)))
            .map(|n| n["id"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("no change set `{title}` in {}", out.stdout));
        fs::read_to_string(
            fs::read_dir(p.join("oxispec/changes"))
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|f| fs::read_to_string(f).is_ok_and(|t| t.contains(&format!("id: {id}\n"))))
                .unwrap(),
        )
        .unwrap()
    };
    let sso = shown("Add sso");
    assert!(
        sso.contains(
            "status: merged\napproved_by: OpenSpec archive\napproved_on: \"2025-03-04\"\n"
        ),
        "{sso}"
    );
    assert!(sso.contains("links:\n  changes:\n"), "{sso}");
    let old = shown("Old idea");
    assert!(
        old.contains("status: merged\napproved_by: OpenSpec archive\n")
            && !old.contains("approved_on"),
        "{old}"
    );
    assert!(shown("Add 2fa").contains("status: draft\n"));
    // Starting a plan again leaves out what was written.
    let again = start(&["--include-archive"]);
    assert_eq!(
        again.iter().filter(|l| l.starts_with("skip")).count(),
        again.len(),
        "{again:?}"
    );
}

// verifies: REQ-ADR-0002.S3
#[test]
fn import_adr_switches_the_adrs_module_on() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init"]).code, 0);
    let from = p.join("docs/adr");
    fs::create_dir_all(&from).unwrap();
    fs::write(
        from.join("0001-use-rust.md"),
        "# 1. Use Rust\n\nDate: 2016-03-01\n\n## Status\n\nAccepted\n\n## Context\n\nSpeed.\n\n## Decision\n\nRust.\n\n## Consequences\n\nSlow.\n",
    )
    .unwrap();
    let out = run(
        p,
        &["import", "adr", "--from", "adr-tools", "--dir", "docs/adr"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("enabled the `adrs` module"),
        "{}",
        out.stdout
    );
    assert!(
        fs::read_to_string(p.join(".oxispec/config.yaml"))
            .unwrap()
            .contains("adrs")
    );
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-IMPORT-0001.S7
#[test]
fn specs_can_be_imported_with_a_status_of_choice() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/auth");
    fs::create_dir_all(&cap).unwrap();
    fs::write(cap.join("spec.md"), OPENSPEC_AUTH).unwrap();
    let out = run(
        p,
        &[
            "import", "specs", "--from", "openspec", "--status", "accepted",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let text = fs::read_to_string(p.join("oxispec/requirements/auth/login.md")).unwrap();
    assert!(text.contains("status: accepted"), "{text}");
}

// verifies: REQ-IMPORT-0002.S5
#[test]
fn a_plan_can_be_narrowed_and_changed_for_several_items_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    openspec_with_a_change(p);
    let out = run(
        p,
        &[
            "import", "plan", "start", "--from", "openspec", "--only", "change", "--json",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let kinds: Vec<_> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["skip", "change", "change"]);
    let out = run(
        p,
        &[
            "import",
            "plan",
            "set",
            "--where",
            "kind=change",
            "--kind",
            "skip",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["import", "plan", "show", "--json"]);
    assert!(
        !out.stdout.contains("\"kind\": \"change\""),
        "{}",
        out.stdout
    );
    let out = run(
        p,
        &[
            "import",
            "plan",
            "set",
            "--where",
            "kind=requirement",
            "--kind",
            "requirement",
            "--title",
            "X",
        ],
    );
    assert_ne!(out.code, 0, "a title is for one item");
    let out = run(p, &["import", "plan", "set", "1", "--where", "kind=skip"]);
    assert_ne!(out.code, 0, "a number and --where together");
}

// verifies: REQ-IMPORT-0004.S1
#[test]
fn a_skipped_item_is_not_written_and_an_empty_plan_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    openspec_with_a_change(p);
    assert_eq!(
        run(p, &["import", "plan", "start", "--from", "openspec"]).code,
        0
    );
    for n in ["1", "2", "3"] {
        assert_eq!(
            run(p, &["import", "plan", "set", n, "--kind", "skip"]).code,
            0
        );
    }
    let out = run(p, &["import", "apply", "--dry-run"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("nothing to write"), "{}", out.stderr);
    assert_eq!(
        run(p, &["import", "plan", "set", "1", "--kind", "requirement"]).code,
        0
    );
    let out = run(p, &["import", "apply"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("skipped item 2"), "{}", out.stdout);
    assert!(!p.join("oxispec/changes").read_dir().unwrap().any(|_| true));
}

// verifies: REQ-DOCS-0001.S2
#[test]
fn the_committed_reference_matches_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference");
    let out = run(
        dir.path(),
        &[
            "docs",
            "reference",
            "--check",
            "--out",
            committed.to_str().unwrap(),
        ],
    );
    assert_eq!(
        out.code, 0,
        "docs/reference is out of date. Run: cargo run -- docs reference\n{}",
        out.stderr
    );
}

// verifies: REQ-DOCS-0001.S4
#[test]
fn every_command_is_named_in_the_hand_written_docs() {
    let dir = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let help = run(dir.path(), &["--help"]).stdout;
    let commands: Vec<&str> = help
        .lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|c| *c != "help")
        .collect();
    assert!(commands.len() > 40, "{commands:?}");
    let mut text = std::fs::read_to_string(root.join("README.md")).unwrap();
    let mut stack = vec![root.join("docs")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                if !path.ends_with("reference") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|x| x == "md") {
                text.push_str(&std::fs::read_to_string(&path).unwrap());
            }
        }
    }
    let missing: Vec<&&str> = commands
        .iter()
        .filter(|c| !text.contains(&format!("oxispec {c}")))
        .collect();
    assert!(
        missing.is_empty(),
        "commands with no word in README.md or docs/ (outside docs/reference): {missing:?}. Describe them in the docs."
    );
}

// verifies: REQ-DOCS-0001.S1
// verifies: REQ-DOCS-0001.S2
#[test]
fn docs_reference_writes_the_commands_and_the_codes_and_check_notices_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["docs", "reference", "--out", "ref"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let commands = fs::read_to_string(p.join("ref/commands.md")).unwrap();
    for name in [
        "`oxispec check`",
        "`oxispec import plan start`",
        "`oxispec docs reference`",
    ] {
        assert!(commands.contains(name), "{name} is missing");
    }
    assert!(
        !commands.contains("--no-cache`:"),
        "global options are listed once"
    );
    let tools = fs::read_to_string(p.join("ref/mcp-tools.md")).unwrap();
    assert!(tools.contains("## `spec_propose_change`"), "{tools}");
    assert!(tools.contains("Needs the `tests` module."), "{tools}");
    assert!(tools.contains("Writes files."), "{tools}");
    let codes = fs::read_to_string(p.join("ref/check-codes.md")).unwrap();
    assert!(codes.contains("| E002 | error |"), "{codes}");

    assert_eq!(
        run(p, &["docs", "reference", "--check", "--out", "ref"]).code,
        0
    );
    fs::write(p.join("ref/check-codes.md"), "old\n").unwrap();
    let out = run(p, &["docs", "reference", "--check", "--out", "ref"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("out of date"), "{}", out.stderr);
}

// verifies: REQ-DOCS-0001.S3
#[test]
fn every_relative_link_in_the_guide_and_the_reference_points_at_a_file() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let mut checked = 0;
    for folder in ["guide", "reference"] {
        for entry in fs::read_dir(docs.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap();
            for part in text.split("](").skip(1) {
                let target = part.split(')').next().unwrap();
                let file = target.split('#').next().unwrap();
                if file.is_empty() || file.starts_with("http") {
                    continue;
                }
                assert!(
                    path.parent().unwrap().join(file).exists(),
                    "{} links to {file}, which does not exist",
                    path.display()
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 20, "only {checked} links were checked");
}

/// A project with an entity `order` (ENT-0001) that has two attributes, and a requirement that is
/// about it and one that claims something about `order.total`. The first commit is on `main`.
fn entity_project(p: &Path) {
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(p, &["new", "entity", "Order"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("ENT-0001"), "{}", out.stdout);
    let file = p.join("oxispec/entities/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace(
            "#  total: {type: int}\n#  status: {type: enum, values: [open, paid, shipped]}",
            "  total: {type: int}\n  status: {type: enum, values: [open, paid, shipped]}",
        ),
    )
    .unwrap();
    run(p, &["new", "requirement", "orders", "Pay an order"]);
    let out = run(p, &["link", "REQ-ORDERS-0001", "about", "ENT-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    run(p, &["new", "requirement", "orders", "Limit an order"]);
    let limit = p.join("oxispec/requirements/orders/limit-an-order.md");
    let text = fs::read_to_string(&limit).unwrap();
    fs::write(
        &limit,
        format!(
            "{}\n```claims\norder.total <= 1000\n```\n",
            text.replace("status: draft", "status: accepted")
        ),
    )
    .unwrap();
    commit_all(p, "an order entity");
    git(p, &["checkout", "-q", "-b", "feature"]);
}

// verifies: REQ-ENTITY-0004.S1
// verifies: REQ-ENTITY-0004.S2
#[test]
fn entities_are_made_listed_and_followed_to_what_depends_on_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    let out = run(p, &["entities"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("ENT-0001  order"), "{}", out.stdout);
    assert!(out.stdout.contains("order.total  int"), "{}", out.stdout);
    assert!(
        out.stdout
            .contains("order.status  enum: open, paid, shipped"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("2 depend on it"), "{}", out.stdout);

    let out = run(p, &["entities", "ENT-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("REQ-ORDERS-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("(about ENT-0001)"), "{}", out.stdout);
    assert!(
        out.stdout.contains("(claims order.total)"),
        "{}",
        out.stdout
    );

    let v = json(&run(p, &["entities", "ENT-0001", "--json"]));
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["entities"][0]["attributes"]["total"]["type"], "int");
    assert_eq!(v["entities"][0]["affected"].as_array().unwrap().len(), 2);
    assert_eq!(v["entities"][0]["affected"][0]["distance"], 1);

    let out = run(p, &["entities", "ENT-0099"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("no entity ENT-0099"), "{}", out.stderr);

    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--preset", "minimal"]).code, 0);
    for args in [&["entities"][..], &["new", "entity", "Order"][..]] {
        let out = run(other.path(), args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains("consistency"), "{}", out.stderr);
    }
}

// verifies: REQ-ENTITY-0005.S1
#[test]
fn ci_says_what_an_entity_change_touches_and_whether_it_can_break_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    // Nothing changed in the entity: nothing is said about it.
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(json(&out)["entities"].as_array().unwrap().len(), 0);

    // A new value is compatible, and a removed attribute is not.
    let file = p.join("oxispec/entities/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("shipped]", "shipped, returned]")
            .replace("  total: {type: int}\n", ""),
    )
    .unwrap();
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    let e = &v["entities"][0];
    assert_eq!(e["id"], "ENT-0001");
    let kinds: Vec<(&str, bool)> = e["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["kind"].as_str().unwrap(),
                c["breaking"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [("values-added", false), ("attribute-removed", true)],
        "{e}"
    );
    let depends: Vec<&str> = e["affected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(depends, ["REQ-ORDERS-0001", "REQ-ORDERS-0002"], "{e}");
    // The claim on the attribute that is gone is an error of its own, which is what fails the run.
    assert!(
        v["new_findings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("order.total"),
        "{v}"
    );

    let out = run(p, &["ci", "--base", "main"]);
    assert!(
        out.stdout.contains("entity ENT-0001 (order) [breaking]"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("2 depend on it"), "{}", out.stdout);
    let md = p.join("report.md");
    run(
        p,
        &["ci", "--base", "main", "--markdown", md.to_str().unwrap()],
    );
    let comment = fs::read_to_string(md).unwrap();
    assert!(comment.contains("1 entity changed"), "{comment}");
    assert!(comment.contains("`ENT-0001` (order)"), "{comment}");
    assert!(comment.contains("`REQ-ORDERS-0002`"), "{comment}");
}

// verifies: REQ-ENTITY-0006.S1
#[test]
fn mcp_offers_the_entities_tool_with_the_consistency_module() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    let listed = |p: &Path| {
        tool_names(&mcp(
            p,
            &[],
            &[
                rpc(
                    1,
                    "initialize",
                    serde_json::json!({"protocolVersion": "2025-06-18"}),
                ),
                rpc(2, "tools/list", serde_json::json!({})),
            ],
        ))
    };
    assert!(listed(p).contains(&"spec_entities".to_string()));
    let (is_error, text) = call_tool(p, "spec_entities", serde_json::json!({"id": "ENT-0001"}));
    assert!(!is_error, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["entities"][0]["name"], "order");
    assert_eq!(v["entities"][0]["affected"].as_array().unwrap().len(), 2);
    let (is_error, _) = call_tool(p, "spec_entities", serde_json::json!({"id": "--json"}));
    assert!(is_error);
    let (is_error, _) = call_tool(p, "spec_entities", serde_json::json!({"depth": 9}));
    assert!(is_error);

    let other = tempfile::tempdir().unwrap();
    assert_eq!(run(other.path(), &["init", "--preset", "minimal"]).code, 0);
    assert_eq!(run(other.path(), &["modules", "add", "mcp"]).code, 0);
    assert!(!listed(other.path()).contains(&"spec_entities".to_string()));
}

// verifies: REQ-ENTITY-0007.S1
// verifies: REQ-ENTITY-0008.S1
#[test]
fn the_code_that_represents_an_entity_is_shown_and_missing_fields_are_warned_about() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(
        p.join("src/order.rs"),
        "// spec: ENT-0001\npub struct Order {\n    pub total: i64,\n}\n",
    )
    .unwrap();
    commit_all(p, "the order struct");

    let out = run(p, &["entities", "ENT-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("code  src/order.rs:1  Order (struct_item)  fields: total"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("no field for `order.status`"),
        "{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("no field for `order.total`"),
        "{}",
        out.stdout
    );
    let out = run(p, &["entities"]);
    assert!(out.stdout.contains("1 places in code"), "{}", out.stdout);

    let v = json(&run(p, &["entities", "ENT-0001", "--json"]));
    assert_eq!(v["entities"][0]["code"][0]["symbol"], "Order");
    assert_eq!(v["entities"][0]["code"][0]["fields"][0], "total");
    assert_eq!(v["entities"][0]["missing_in_code"][0], "status");

    // `ci` warns about the attribute the code has no field for. It is a warning, so it fails
    // the run only with --strict.
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let v = json(&out);
    let warned = v["new_findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["code"] == "W025" && f["message"].as_str().unwrap().contains("`status`"));
    assert!(warned, "{v}");
    assert_eq!(run(p, &["ci", "--base", "main", "--strict"]).code, 1);

    // Naming the field in the code settles it, in the case of the language too.
    fs::write(
        p.join("src/order.rs"),
        "// spec: ENT-0001\npub struct Order {\n    pub total: i64,\n    pub Status: String,\n}\n",
    )
    .unwrap();
    let v = json(&run(p, &["entities", "ENT-0001", "--json"]));
    assert_eq!(
        v["entities"][0]["missing_in_code"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    // When the entity changes, `ci` names the code that represents it.
    let file = p.join("oxispec/entities/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("  total: {type: int}\n", "")).unwrap();
    let out = run(p, &["ci", "--base", "main"]);
    assert!(
        out.stdout.contains("code: src/order.rs:1 Order"),
        "{}",
        out.stdout
    );
    let v = json(&run(p, &["ci", "--base", "main", "--json"]));
    assert_eq!(v["entities"][0]["code"][0]["path"], "src/order.rs");
}

// verifies: REQ-ENTITY-0007.S2
#[test]
fn code_that_represents_an_entity_is_suspect_when_either_side_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(
        p.join("src/order.rs"),
        "// spec: ENT-0001\npub struct Order {\n    pub total: i64,\n    pub status: String,\n}\n",
    )
    .unwrap();
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    let out = run(p, &["suspect"]);
    assert!(out.stdout.contains("1 ok, 0 suspect"), "{}", out.stdout);

    // The struct changes.
    fs::write(
        p.join("src/order.rs"),
        "// spec: ENT-0001\npub struct Order {\n    pub total: i64,\n    pub status: String,\n    pub note: String,\n}\n",
    )
    .unwrap();
    let out = run(p, &["suspect"]);
    assert!(out.stdout.contains("ENT-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("0 ok, 1 suspect"), "{}", out.stdout);
    assert_eq!(run(p, &["confirm", "ENT-0001"]).code, 0);
    assert!(run(p, &["suspect"]).stdout.contains("1 ok, 0 suspect"));

    // The entity changes.
    let file = p.join("oxispec/entities/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("shipped]", "shipped, returned]")).unwrap();
    let out = run(p, &["suspect"]);
    assert!(out.stdout.contains("0 ok, 1 suspect"), "{}", out.stdout);
}

// verifies: REQ-ENTITY-0009.S3
#[test]
fn a_node_about_an_entity_is_reviewed_again_when_the_entity_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    entity_project(p);
    let out = run(p, &["suspect"]);
    assert!(out.stdout.contains("unreviewed"), "{}", out.stdout);
    assert_eq!(run(p, &["confirm", "--all"]).code, 0);
    let out = run(p, &["suspect"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("1 reviewed, 0 to review"),
        "{}",
        out.stdout
    );
    commit_all(p, "reviewed");

    // Reworded prose is not a change.
    let file = p.join("oxispec/entities/0001-order.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("What it is,", "A note on what it is,")).unwrap();
    assert_eq!(run(p, &["suspect"]).code, 0);

    // A new attribute is, and the node that is about the entity has to be looked at.
    fs::write(
        &file,
        text.replace(
            "  total: {type: int}\n",
            "  total: {type: int}\n  note: {type: bool}\n",
        ),
    )
    .unwrap();
    let out = run(p, &["suspect"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("W026"), "{}", out.stdout);
    assert!(
        out.stdout.contains("REQ-ORDERS-0001 is about ENT-0001"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("1 to review"), "{}", out.stdout);
    let v = json(&run(p, &["suspect", "--json"]));
    assert_eq!(v["reviews"]["suspect"], 1);
    assert_eq!(v["failed"], true);

    let out = run(p, &["entities", "ENT-0001"]);
    assert!(out.stdout.contains("REQ-ORDERS-0001"), "{}", out.stdout);
    assert!(out.stdout.contains("NEEDS REVIEW"), "{}", out.stdout);
    let v = json(&run(p, &["entities", "ENT-0001", "--json"]));
    let flags: Vec<(&str, bool)> = v["entities"][0]["affected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["id"].as_str().unwrap(),
                a["needs_review"].as_bool().unwrap(),
            )
        })
        .collect();
    assert!(flags.contains(&("REQ-ORDERS-0001", true)), "{flags:?}");
    assert!(flags.contains(&("REQ-ORDERS-0002", false)), "{flags:?}");

    // `ci` warns, and fails only with --strict.
    let out = run(p, &["ci", "--base", "main", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let warned = json(&out)["new_findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["code"] == "W026");
    assert!(warned);
    assert_eq!(run(p, &["ci", "--base", "main", "--strict"]).code, 1);

    // Looking at the node and confirming it settles it, and the lock file keeps that.
    let out = run(p, &["confirm", "REQ-ORDERS-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("about an entity"), "{}", out.stdout);
    assert_eq!(run(p, &["suspect"]).code, 0);
    let lock = fs::read_to_string(p.join(".oxispec/trace.lock.json")).unwrap();
    assert!(lock.contains("about REQ-ORDERS-0001 ENT-0001"), "{lock}");
    let out = run(p, &["ci", "--base", "main", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

// spec: REQ-RELEASE-0006
// verifies: REQ-RELEASE-0006.S1
#[test]
fn each_published_crate_carries_the_license_texts_of_the_project() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for crate_dir in [
        "crates/oxispec-core",
        "crates/oxispec-cli",
        "crates/oxispec-embed",
    ] {
        for license in ["LICENSE-MIT", "LICENSE-APACHE"] {
            let own = fs::read_to_string(root.join(crate_dir).join(license))
                .unwrap_or_else(|e| panic!("{crate_dir} has no {license}: {e}"));
            let project = fs::read_to_string(root.join(license)).unwrap();
            assert_eq!(
                own, project,
                "{crate_dir}/{license} differs from the project's"
            );
        }
    }
}

// verifies: REQ-SEARCH-0003.S1
// verifies: REQ-SEARCH-0003.S2
#[test]
fn nodes_are_listed_by_type_and_domain_and_shown_with_their_text() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    for (cap, body) in [("auth", OPENSPEC_AUTH), ("post-candidates", OPENSPEC_AUTH)] {
        let d = p.join("openspec/specs").join(cap);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("spec.md"), body).unwrap();
    }
    assert_eq!(run(p, &["import", "specs", "--from", "openspec"]).code, 0);
    let out = run(
        p,
        &[
            "list",
            "--type",
            "requirement",
            "--domain",
            "post-candidates",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("REQ-POST-CANDIDATES-0001"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("REQ-AUTH-"), "{}", out.stdout);
    assert!(out.stdout.contains("1 node(s)"), "{}", out.stdout);
    let out = run(p, &["show", "REQ-AUTH-0001", "--text"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("The system SHALL sign users in."),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("type: requirement"), "{}", out.stdout);
}

// verifies: REQ-FORMAT-0007.S1
#[test]
fn a_node_is_found_verified_and_linked_by_its_alias() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("oxispec/requirements/car")).unwrap();
    fs::write(
        p.join("oxispec/requirements/car/slides.md"),
        "---\nid: REQ-CAR-1\ntype: requirement\nstatus: accepted\naliases: [CAR-1]\n---\n### Requirement: CAR-1 Slides\nThe system SHALL build slides.\n\n#### Scenario: One by one {#S1}\n- **WHEN** a slide is asked for\n- **THEN** it is built\n",
    )
    .unwrap();
    fs::write(
        p.join("oxispec/requirements/car/other.md"),
        "---\nid: REQ-CAR-2\ntype: requirement\nstatus: accepted\nlinks:\n  refines: [CAR-1]\n---\n### Requirement: More\nThe system SHALL do more.\n\n#### Scenario: More {#S1}\n- **WHEN** a\n- **THEN** b\n",
    )
    .unwrap();
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(
        p.join("src/slides.rs"),
        "// verifies: CAR-1.S1\nfn slides_are_built() {}\n",
    )
    .unwrap();

    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["show", "CAR-1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("REQ-CAR-1"), "{}", out.stdout);
    assert!(
        out.stdout.contains("REQ-CAR-2"),
        "linked from: {}",
        out.stdout
    );
    let out = run(p, &["search", "CAR-1", "--json"]);
    assert!(out.stdout.contains("REQ-CAR-1"), "{}", out.stdout);
    let out = run(p, &["trace", "REQ-CAR-1"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("src/slides.rs"), "{}", out.stdout);
    let out = run(p, &["coverage", "--json"]);
    assert!(out.stdout.contains("\"verified\": 1"), "{}", out.stdout);
}

// verifies: REQ-PROJECT-0004.S1
#[test]
fn a_new_project_keeps_its_documents_in_the_oxispec_folder() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    assert!(
        fs::read_to_string(p.join(".oxispec/config.yaml"))
            .unwrap()
            .contains("docs_dir: oxispec\n")
    );
    let out = run(p, &["new", "requirement", "auth", "Timeout"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("oxispec/requirements/auth").is_dir());
    for sub in ["changes", "adr", "releases", "architecture", "risks"] {
        assert!(p.join("oxispec").join(sub).is_dir(), "{sub}");
    }
    assert!(!p.join("specs").exists() && !p.join("architecture").exists());
}

// verifies: REQ-PROJECT-0004.S2
#[test]
fn documents_are_written_in_the_folder_the_project_chose() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let out = run(p, &["init", "--preset", "full", "--docs-dir", "docs/spec/"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("docs/spec/"), "{}", out.stdout);
    assert_eq!(run(p, &["new", "requirement", "auth", "Timeout"]).code, 0);
    assert_eq!(run(p, &["new", "adr", "Use a queue"]).code, 0);
    assert_eq!(run(p, &["new", "change", "Tighten"]).code, 0);
    assert!(p.join("docs/spec/requirements/auth").is_dir());
    assert_eq!(fs::read_dir(p.join("docs/spec/adr")).unwrap().count(), 1);
    assert_eq!(
        fs::read_dir(p.join("docs/spec/changes")).unwrap().count(),
        1
    );
    // An import writes there too, and finds what an earlier import wrote there.
    let cap = p.join("openspec/specs/bin");
    fs::create_dir_all(&cap).unwrap();
    fs::write(
        cap.join("spec.md"),
        "### Requirement: BIN-1 Delete\nThe system SHALL delete.\n#### Scenario: a\n- **WHEN** a\n- **THEN** b\n",
    )
    .unwrap();
    let out = run(p, &["import", "specs", "--from", "openspec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("docs/spec/requirements/bin").is_dir());
    let out = run(
        p,
        &["import", "plan", "start", "--from", "openspec", "--json"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("\"skip\""), "{}", out.stdout);
    assert!(!p.join("specs").exists());
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-PROJECT-0004.S3
#[test]
fn a_project_without_docs_dir_keeps_writing_in_specs() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    // The config of a project from before has no `docs_dir`.
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("docs_dir: oxispec\n", "")).unwrap();
    fs::remove_dir_all(p.join("oxispec")).unwrap();
    assert_eq!(run(p, &["new", "requirement", "auth", "Timeout"]).code, 0);
    assert_eq!(run(p, &["new", "adr", "Use a queue"]).code, 0);
    assert_eq!(run(p, &["modules", "remove", "risks"]).code, 0);
    assert_eq!(run(p, &["modules", "add", "risks"]).code, 0);
    assert!(p.join("specs/risks").is_dir());
    assert!(p.join("specs/requirements/auth").is_dir());
    assert!(p.join("specs/adr").is_dir());
    assert!(!p.join("oxispec").exists());
    let out = run(p, &["new", "architecture", "component", "Shop"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("architecture/model").is_dir(), "{}", out.stdout);
    // Saving the config says the folder out loud.
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("docs_dir: specs\n"),
        "{}",
        fs::read_to_string(&config).unwrap()
    );
}

// verifies: REQ-PROJECT-0004.S4
#[test]
fn a_folder_outside_the_project_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    for bad in [
        "/tmp/docs",
        "../docs",
        "a/../../b",
        ".git",
        ".oxispec/x",
        "",
    ] {
        let out = run(p, &["init", "--docs-dir", bad]);
        assert_ne!(out.code, 0, "`{bad}` was accepted: {}", out.stdout);
        assert!(!p.join(".oxispec").exists(), "`{bad}` left a project");
    }
    assert_eq!(run(p, &["init"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        text.replace("docs_dir: oxispec", "docs_dir: ../out"),
    )
    .unwrap();
    let out = run(p, &["list"]);
    assert_ne!(out.code, 0);
    assert!(
        format!("{}{}", out.stdout, out.stderr).contains("docs_dir"),
        "{}{}",
        out.stdout,
        out.stderr
    );
}

fn moved_project(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "full"]).code, 0);
    assert_eq!(run(p, &["new", "requirement", "auth", "Timeout"]).code, 0);
    assert_eq!(run(p, &["new", "adr", "Use a queue"]).code, 0);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
}

fn node_count(p: &Path) -> String {
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    out.stdout.lines().last().unwrap_or("").to_string()
}

// verifies: REQ-PROJECT-0005.S1
// verifies: REQ-PROJECT-0005.S2
// verifies: REQ-PROJECT-0005.S5
#[test]
fn the_documents_can_be_moved_to_another_folder() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    moved_project(p);
    let before = node_count(p);
    fs::write(
        p.join("README.md"),
        "See oxispec/requirements/auth for the specs.\n",
    )
    .unwrap();

    let out = run(p, &["move-docs", "docs/spec", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("oxispec/adr") && out.stdout.contains("can move"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("README.md (1)"),
        "a file that names the folder is listed: {}",
        out.stdout
    );
    assert!(p.join("oxispec/adr").is_dir() && !p.join("docs/spec").exists());

    let out = run(p, &["move-docs", "docs/spec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("docs/spec/adr").is_dir());
    assert!(p.join("docs/spec/requirements/auth").is_dir());
    assert!(!p.join("oxispec").exists(), "the old folder is gone");
    assert!(
        fs::read_to_string(p.join(".oxispec/config.yaml"))
            .unwrap()
            .contains("docs_dir: docs/spec\n")
    );
    assert_eq!(
        fs::read_to_string(p.join("README.md")).unwrap(),
        "See oxispec/requirements/auth for the specs.\n",
        "the file that names the folder is left alone"
    );
    // The same nodes, the same link, and the next node goes to the new place.
    assert_eq!(node_count(p), before);
    let out = run(p, &["show", "REQ-AUTH-0001"]);
    assert!(out.stdout.contains("ADR-0001"), "{}", out.stdout);
    assert_eq!(run(p, &["new", "requirement", "auth", "Lock"]).code, 0);
    assert_eq!(
        fs::read_dir(p.join("docs/spec/requirements/auth"))
            .unwrap()
            .count(),
        2
    );
    assert!(!p.join("oxispec").exists());
}

// verifies: REQ-PROJECT-0005.S3
#[test]
fn a_project_from_before_can_move_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    moved_project(p);
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("docs_dir: oxispec\n", "")).unwrap();
    // Put the files where such a project keeps them.
    fs::rename(p.join("oxispec/requirements"), p.join("specs-tmp")).unwrap();
    fs::create_dir_all(p.join("specs")).unwrap();
    fs::rename(p.join("specs-tmp"), p.join("specs/requirements")).unwrap();
    fs::rename(p.join("oxispec/adr"), p.join("specs/adr")).unwrap();
    fs::create_dir_all(p.join("architecture")).unwrap();
    fs::rename(p.join("oxispec/architecture"), p.join("architecture/model")).unwrap();
    fs::remove_dir_all(p.join("oxispec")).unwrap();
    let before = node_count(p);

    let out = run(p, &["move-docs", "oxispec"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("oxispec/requirements/auth").is_dir());
    assert!(p.join("oxispec/architecture").is_dir());
    assert!(!p.join("architecture").exists() && !p.join("specs").exists());
    assert_eq!(node_count(p), before);

    let out = run(p, &["move-docs", "specs"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("specs/requirements/auth").is_dir());
    assert!(p.join("architecture/model").is_dir());
    assert!(!p.join("oxispec").exists());
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("docs_dir: specs\n"),
        "{}",
        fs::read_to_string(&config).unwrap()
    );
    assert_eq!(node_count(p), before);
}

// verifies: REQ-PROJECT-0005.S4
#[test]
fn a_move_that_is_in_the_way_is_refused_before_anything_moves() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    moved_project(p);
    let config = p.join(".oxispec/config.yaml");
    let config_before = fs::read_to_string(&config).unwrap();
    let refused = |to: &str| {
        let out = run(p, &["move-docs", to]);
        assert_ne!(out.code, 0, "`{to}` was accepted: {}", out.stdout);
        assert_eq!(fs::read_to_string(&config).unwrap(), config_before, "{to}");
        assert!(p.join("oxispec/adr").is_dir(), "{to}");
        format!("{}{}", out.stdout, out.stderr)
    };
    assert!(refused("oxispec").contains("already"));
    assert!(refused("oxispec/inner").contains("inside"));
    refused("../outside");
    refused("/tmp/outside");
    refused(".git/docs");
    // A folder that already has an `adr` is not written over, and the other folders stay.
    fs::create_dir_all(p.join("docs/adr")).unwrap();
    fs::write(p.join("docs/adr/keep.md"), "mine\n").unwrap();
    let said = refused("docs");
    assert!(said.contains("docs/adr"), "{said}");
    assert_eq!(
        fs::read_to_string(p.join("docs/adr/keep.md")).unwrap(),
        "mine\n"
    );
    assert!(p.join("oxispec/requirements/auth").is_dir());
    assert!(!p.join("docs/requirements").exists());
}

// verifies: REQ-PROJECT-0005.S6
#[test]
fn the_move_reports_the_new_folder_and_what_clashes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    moved_project(p);
    // A new folder that is not there yet.
    let out = run(p, &["move-docs", "docs", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("docs/ does not exist; it will be created"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("can move"), "{}", out.stdout);
    // A folder with things in it, two of which have the names of OxiSpec's folders.
    for d in ["docs/adr", "docs/changes", "docs/notes"] {
        fs::create_dir_all(p.join(d)).unwrap();
        fs::write(p.join(d).join("x.md"), "x\n").unwrap();
    }
    fs::write(p.join("docs/README.md"), "readme\n").unwrap();
    for dry in [true, false] {
        let mut args = vec!["move-docs", "docs"];
        if dry {
            args.push("--dry-run");
        }
        let out = run(p, &args);
        assert_ne!(out.code, 0, "{}", out.stdout);
        let o = &out.stdout;
        assert!(
            o.contains("docs/ exists and has 4 item(s): README.md, adr/, changes/, notes/"),
            "{o}"
        );
        assert!(o.contains("CLASH, a folder with 1 item(s) is there"), "{o}");
        assert!(o.contains("oxispec/requirements"), "{o}");
        assert!(o.contains("2 of "), "{o}");
        assert!(o.contains("Rename or move these in docs/"), "{o}");
        assert!(
            o.contains("    docs/adr\n") && o.contains("    docs/changes\n"),
            "{o}"
        );
        assert!(
            !o.contains("    docs/notes"),
            "a folder that does not clash is not asked for: {o}"
        );
    }
    // Nothing moved, and the same facts are in the JSON.
    assert!(p.join("oxispec/adr").is_dir() && !p.join("docs/requirements").exists());
    let out = run(p, &["move-docs", "docs", "--dry-run", "--json"]);
    assert_ne!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["can_move"], false);
    assert_eq!(v["target"]["exists"], true);
    let clashing: Vec<_> = v["folders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["status"] == "clash")
        .map(|f| f["to"].as_str().unwrap())
        .collect();
    assert_eq!(clashing, ["docs/changes", "docs/adr"]);
    // After the person renames them, the move goes through and leaves the rest alone.
    fs::rename(p.join("docs/adr"), p.join("docs/old-adr")).unwrap();
    fs::rename(p.join("docs/changes"), p.join("docs/old-changes")).unwrap();
    let out = run(p, &["move-docs", "docs"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(p.join("docs/adr").is_dir() && p.join("docs/notes/x.md").is_file());
    assert_eq!(
        fs::read_to_string(p.join("docs/README.md")).unwrap(),
        "readme\n"
    );
}

// verifies: REQ-CHANGE-0005.S1
// verifies: REQ-CHANGE-0005.S2
#[test]
fn a_change_set_shows_its_progress_and_the_tasks_that_name_a_requirement() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let out = run(p, &["new", "requirement", "auth", "Sign in"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run(p, &["new", "change", "Tighten sign in"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let change = fs::read_dir(p.join("oxispec/changes"))
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let text = fs::read_to_string(&change).unwrap();
    assert!(text.contains("## Tasks"), "{text}");
    fs::write(
        &change,
        format!(
            "{}\n- [x] 1.1 Guard the form (REQ-AUTH-0001.S1)\n- [ ] 1.2 Test it\n",
            text.trim_end()
        ),
    )
    .unwrap();
    let out = run(p, &["show", "CHG-0001"]);
    assert!(out.stdout.contains("tasks: 1/2 done"), "{}", out.stdout);
    assert!(
        out.stdout.contains("[x] 1.1 Guard the form"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("[ ] 1.2 Test it"), "{}", out.stdout);
    let out = run(p, &["change", "list"]);
    assert!(out.stdout.contains("[1/2 tasks]"), "{}", out.stdout);
    let out = run(p, &["change", "list", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["change_sets"][0]["tasks"]["done"], 1);
    assert_eq!(json["change_sets"][0]["tasks"]["total"], 2);
    // The requirement lists the task that names it, and only that one.
    let out = run(p, &["show", "REQ-AUTH-0001"]);
    assert!(out.stdout.contains("tasks that name it:"), "{}", out.stdout);
    assert!(
        out.stdout.contains("[x] CHG-0001 1.1 Guard the form"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("Test it"), "{}", out.stdout);
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-SEARCH-0004.S1
// verifies: REQ-SEARCH-0004.S2
// verifies: REQ-SEARCH-0004.S3
#[test]
fn a_whole_functionality_is_read_on_one_page() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    let cap = p.join("openspec/specs/account-and-profile");
    fs::create_dir_all(&cap).unwrap();
    let mut spec = String::from("# Account\n\n## Requirements\n\n");
    for i in 1..=11 {
        spec.push_str(&format!(
            "### Requirement: ACCT-{i} Thing number {i}\nThe system SHALL do {i}.\n\n#### Scenario: Works\n- **WHEN** a\n- **THEN** b\n\n"
        ));
    }
    fs::write(cap.join("spec.md"), spec).unwrap();
    let other = p.join("openspec/specs/billing");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("spec.md"), OPENSPEC_AUTH).unwrap();
    assert_eq!(run(p, &["import", "specs", "--from", "openspec"]).code, 0);
    // A change set that changes one of them, and a finished one that does too.
    assert_eq!(run(p, &["new", "change", "Tighten"]).code, 0);
    assert_eq!(run(p, &["new", "change", "Old"]).code, 0);
    assert_eq!(
        run(p, &["link", "CHG-0001", "changes", "REQ-ACCT-3"]).code,
        0
    );
    assert_eq!(
        run(p, &["link", "CHG-0002", "changes", "REQ-ACCT-3"]).code,
        0
    );
    assert_eq!(
        run(p, &["change", "status", "CHG-0002", "in-review", "--force"]).code,
        0
    );
    for status in ["in-review", "approved", "merged"] {
        let args: &[&str] = if status == "approved" {
            &["change", "status", "CHG-0002", status, "--by", "Ann"]
        } else {
            &["change", "status", "CHG-0002", status]
        };
        assert_eq!(run(p, args).code, 0);
    }
    for name in ["account-and-profile", "ACCT", "AccountAndProfile"] {
        let out = run(p, &["read", name]);
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        assert!(
            out.stdout.contains("11 requirement(s), 11 scenario(s)"),
            "{}",
            out.stdout
        );
        assert!(!out.stdout.contains("billing"), "{}", out.stdout);
        // REQ-ACCT-2 comes before REQ-ACCT-10, whatever the letters say.
        let two = out.stdout.find("## REQ-ACCT-2 ").unwrap();
        let ten = out.stdout.find("## REQ-ACCT-10 ").unwrap();
        assert!(two < ten, "{}", out.stdout);
        assert!(
            out.stdout.contains("The system SHALL do 7."),
            "{}",
            out.stdout
        );
        assert!(
            out.stdout.contains("#### Scenario: Works {#S1}"),
            "{}",
            out.stdout
        );
        assert!(out.stdout.contains("## Open change sets"), "{}", out.stdout);
        assert!(out.stdout.contains("CHG-0001 [draft]"), "{}", out.stdout);
        assert!(!out.stdout.contains("CHG-0002"), "{}", out.stdout);
    }
    let out = run(p, &["read", "ACCT", "--status", "accepted"]);
    assert!(out.stdout.contains("0 requirement(s)"), "{}", out.stdout);
    let out = run(p, &["read", "ACCT", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["requirements"].as_array().unwrap().len(), 11);
    assert_eq!(json["requirements"][0]["id"], "REQ-ACCT-1");
    assert!(
        json["requirements"][0]["text"]
            .as_str()
            .unwrap()
            .contains("SHALL do 1")
    );
    assert_eq!(json["open_changes"][0]["id"], "CHG-0001");
    // With no name the functionalities are listed, and an unknown name fails.
    let out = run(p, &["read"]);
    assert!(out.stdout.contains("account-and-profile"), "{}", out.stdout);
    assert!(out.stdout.contains("REQ-ACCT"), "{}", out.stdout);
    assert!(out.stdout.contains("billing"), "{}", out.stdout);
    let out = run(p, &["read", "nothing"]);
    assert_ne!(out.code, 0);
    assert!(
        format!("{}{}", out.stdout, out.stderr).contains("account-and-profile, billing"),
        "{}{}",
        out.stdout,
        out.stderr
    );
}

// verifies: REQ-IMPORT-0005.S1
// verifies: REQ-IMPORT-0005.S2
// verifies: REQ-IMPORT-0005.S3
// verifies: REQ-IMPORT-0005.S4
#[test]
fn the_status_of_requirements_is_set_in_bulk() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    for cap in ["authentication", "billing"] {
        let d = p.join("openspec/specs").join(cap);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("spec.md"), OPENSPEC_AUTH).unwrap();
    }
    assert_eq!(run(p, &["import", "specs", "--from", "openspec"]).code, 0);
    let list = |p: &Path| {
        run(
            p,
            &["list", "--type", "requirement", "--status", "accepted"],
        )
        .stdout
    };
    assert!(list(p).contains("0 node(s)"), "{}", list(p));
    // A dry run says what would change and writes nothing.
    let out = run(
        p,
        &[
            "set-status",
            "accepted",
            "--domain",
            "authentication",
            "--dry-run",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("would change"), "{}", out.stdout);
    assert!(out.stdout.contains("nothing was written"), "{}", out.stdout);
    assert!(list(p).contains("0 node(s)"), "{}", list(p));
    // One functionality, the other stays a draft.
    let out = run(p, &["set-status", "accepted", "--domain", "authentication"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("-> accepted"), "{}", out.stdout);
    let accepted = list(p);
    assert!(accepted.contains("REQ-AUTHENTICATION-"), "{accepted}");
    assert!(!accepted.contains("REQ-BILLING-"), "{accepted}");
    // Running it again changes nothing; --from leaves others alone.
    let out = run(p, &["set-status", "accepted", "--domain", "authentication"]);
    assert!(out.stdout.contains("changed 0"), "{}", out.stdout);
    assert!(out.stdout.contains("already accepted"), "{}", out.stdout);
    let out = run(
        p,
        &[
            "set-status",
            "proposed",
            "--domain",
            "billing",
            "--from",
            "accepted",
        ],
    );
    assert!(out.stdout.contains("left as they are"), "{}", out.stdout);
    // By ID.
    let out = run(p, &["set-status", "accepted", "REQ-BILLING-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(list(p).contains("REQ-BILLING-0001"), "{}", list(p));
    // Refusals.
    let refused = |args: &[&str]| {
        let out = run(p, args);
        assert_ne!(out.code, 0, "{args:?}");
        format!("{}{}", out.stdout, out.stderr)
    };
    // A profile that lists statuses decides which are allowed.
    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!(
            "{text}formats:\n  requirement: gated\nprofiles:\n  gated:\n    type: requirement\n    description: Two statuses\n    statuses: [draft, accepted]\n"
        ),
    )
    .unwrap();
    assert!(refused(&["set-status", "finished", "REQ-BILLING-0001"]).contains("allows"));
    assert_eq!(run(p, &["set-status", "draft", "REQ-BILLING-0001"]).code, 0);
    assert!(refused(&["set-status", "accepted"]).contains("which requirements"));
    assert!(refused(&["set-status", "accepted", "--domain", "nothing"]).contains("billing"));
    assert_eq!(run(p, &["new", "change", "A change"]).code, 0);
    assert!(refused(&["set-status", "accepted", "CHG-0001"]).contains("not a requirement"));
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-CHANGE-0006.S1
// verifies: REQ-CHANGE-0006.S2
// verifies: REQ-CHANGE-0006.S3
#[test]
fn tasks_are_ticked_with_a_command() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    import_project(p);
    assert_eq!(run(p, &["new", "change", "Tighten"]).code, 0);
    let change = fs::read_dir(p.join("oxispec/changes"))
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let before = fs::read_to_string(&change).unwrap();
    let text = format!(
        "{}\n- [ ] 1.1 First\n- [ ] 1.2 Second\n- [X] Third has no number\n\n#### 2. More\n\n- [ ] 2.1 Fourth\n- [ ] 2.1 Fourth again\n",
        before.trim_end()
    );
    fs::write(&change, &text).unwrap();
    let progress = |p: &Path| run(p, &["show", "CHG-0001"]).stdout;
    assert!(progress(p).contains("tasks: 1/5 done"), "{}", progress(p));
    // By number and by place.
    let out = run(p, &["change", "task", "done", "CHG-0001", "1.1", "#4"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("1.1 done"), "{}", out.stdout);
    assert!(out.stdout.contains("3/5 tasks done"), "{}", out.stdout);
    let after = fs::read_to_string(&change).unwrap();
    assert_eq!(
        after,
        text.replacen("- [ ] 1.1 First", "- [x] 1.1 First", 1)
            .replacen("- [ ] 2.1 Fourth\n", "- [x] 2.1 Fourth\n", 1)
    );
    // A task that is as asked is left; undo unticks both kinds of box.
    let out = run(p, &["change", "task", "done", "CHG-0001", "1.1"]);
    assert!(out.stdout.contains("nothing to change"), "{}", out.stdout);
    let out = run(p, &["change", "task", "undo", "CHG-0001", "--all"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("0/5 tasks done"), "{}", out.stdout);
    assert_eq!(
        fs::read_to_string(&change).unwrap(),
        text.replace("[X]", "[ ]")
    );
    // Refusals leave the file alone.
    let kept = fs::read_to_string(&change).unwrap();
    let refused = |args: &[&str]| {
        let out = run(p, args);
        assert_ne!(out.code, 0, "{args:?}");
        format!("{}{}", out.stdout, out.stderr)
    };
    assert!(refused(&["change", "task", "done", "CHG-0001", "9.9"]).contains("1.1, 1.2"));
    assert!(refused(&["change", "task", "done", "CHG-0001", "#9"]).contains("no task"));
    assert!(refused(&["change", "task", "done", "CHG-0001", "2.1"]).contains("more than one"));
    assert!(refused(&["change", "task", "done", "CHG-0001"]).contains("which tasks"));
    assert_eq!(fs::read_to_string(&change).unwrap(), kept);
    assert_eq!(run(p, &["new", "requirement", "auth", "Sign in"]).code, 0);
    assert!(
        refused(&["change", "task", "done", "REQ-AUTH-0001", "1.1"]).contains("not a change set")
    );
    fs::write(&change, before).unwrap();
    assert!(refused(&["change", "task", "done", "CHG-0001", "--all"]).contains("no tasks"));
}

// verifies: REQ-IDS-0001.S3
// verifies: REQ-IDS-0003.S2
#[test]
fn trace_lists_where_an_id_is_named_when_a_pattern_knows_it_and_no_node_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::write(
        p.join("a.test.ts"),
        "it('TC-CAT-1200..1201 lists programs', () => {});\n// verifies: KAN-7\n",
    )
    .unwrap();
    let out = run(p, &["trace", "TC-CAT-1200"]);
    assert_ne!(out.code, 0);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str(
        "trace:\n  test_ids: ['TC-[A-Z]+-[0-9]+']\nids:\n  TC: 'TC-[A-Z]+-[0-9]+'\nexternal:\n  KAN:\n    pattern: 'KAN-[0-9]+'\n    url: https://example.atlassian.net/browse/{id}\n",
    );
    fs::write(&config, text).unwrap();
    let out = run(p, &["trace", "TC-CAT-1201"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("no node of its own"), "{}", out.stdout);
    assert!(out.stdout.contains("a.test.ts:1"), "{}", out.stdout);
    let out = run(p, &["trace", "KAN-7", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("https://example.atlassian.net/browse/KAN-7"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("a.test.ts"), "{}", out.stdout);
    // A pattern ID with no node is not an error for coverage or check.
    assert_eq!(run(p, &["coverage"]).code, 0);
}

fn sources_project(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("docs/cat")).unwrap();
    fs::write(
        p.join("docs/cat/test-cases.md"),
        "# Cases\n\n| ID | Title | Verifies | Priority |\n|---|---|---|---|\n| TC-CAT-001 | Lists programs | US-CAT-001, US-CAT-002..US-CAT-003 | P1 |\n| TC-CAT-002 | Opens one | US-CAT-009 | P2 |\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/cat/spec.md"),
        "---\nid: US-CAT-001\ntype: requirement\n---\n### Requirement: Browse\nThe catalog SHALL list programs.\n\n#### Scenario: Anon {#S1}\n- **WHEN** a\n- **THEN** b\n",
    )
    .unwrap();
    fs::write(
        p.join("a.test.ts"),
        "it('TC-CAT-001 lists programs', () => {});\n",
    )
    .unwrap();
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("trace:\n  test_ids: ['TC-[A-Z]+-[0-9]+']\nsources:\n  - files: 'docs/*/test-cases.md'\n    table:\n      id: 1\n      id_pattern: 'TC-[A-Z]+-[0-9]+'\n      type: test-case\n      title: 2\n      links: { verifies: 3 }\n      fields: { priority: 4 }\n");
    fs::write(&config, text).unwrap();
}

// verifies: REQ-SOURCES-0001.S4
#[test]
fn a_row_of_a_table_is_shown_traced_and_checked_like_a_node() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    sources_project(p);
    let out = run(p, &["show", "TC-CAT-001", "--text"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("docs/cat/test-cases.md:5"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("priority: P1"), "{}", out.stdout);
    assert!(out.stdout.contains("Lists programs"), "{}", out.stdout);
    let out = run(p, &["trace", "TC-CAT-001"]);
    assert!(out.stdout.contains("a.test.ts:1"), "{}", out.stdout);
    // US-CAT-002 and US-CAT-009 do not exist.
    let out = run(p, &["check"]);
    assert!(out.stdout.contains("US-CAT-009"), "{}", out.stdout);
    assert!(out.stdout.contains("US-CAT-002"), "{}", out.stdout);
}

// verifies: REQ-SOURCES-0002.S1
#[test]
fn commands_that_write_a_node_refuse_a_row_and_leave_the_document_alone() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    sources_project(p);
    let before = fs::read_to_string(p.join("docs/cat/test-cases.md")).unwrap();
    let out = run(p, &["link", "TC-CAT-001", "verifies", "US-CAT-001"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("a row of a table"), "{}", out.stderr);
    let out = run(p, &["set-status", "accepted", "TC-CAT-001"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("a row of a table"), "{}", out.stderr);
    assert_eq!(
        fs::read_to_string(p.join("docs/cat/test-cases.md")).unwrap(),
        before
    );
}

// verifies: REQ-SOURCES-0002.S2
#[test]
fn a_revision_does_not_have_the_rows_so_rollback_and_diff_leave_them_alone() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    sources_project(p);
    commit_all(p, "first");
    fs::write(p.join("notes.txt"), "x\n").unwrap();
    commit_all(p, "second");
    let table = fs::read_to_string(p.join("docs/cat/test-cases.md")).unwrap();
    let out = run(p, &["rollback", "HEAD~1", "--all", "--dry-run"]);
    assert!(
        !out.stdout.contains("TC-CAT-001"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    let out = run(p, &["rollback", "HEAD~1", "TC-CAT-001"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("a row of a table"), "{}", out.stderr);
    let out = run(p, &["diff", "HEAD~1"]);
    assert!(!out.stdout.contains("TC-CAT-001"), "{}", out.stdout);
    assert_eq!(
        fs::read_to_string(p.join("docs/cat/test-cases.md")).unwrap(),
        table
    );
}

// verifies: REQ-SOURCES-0003.S3
#[test]
fn a_heading_with_an_id_is_shown_and_traced_and_not_written() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("docs")).unwrap();
    let spec = "# Catalog\n\n## US-CAT-001: Browse programs\n\nA visitor browses.\n\n## Other\n";
    fs::write(p.join("docs/spec.md"), spec).unwrap();
    fs::write(p.join("a.test.ts"), "it('US-CAT-001 browses', () => {});\n").unwrap();
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("trace:\n  test_ids: ['US-[A-Z]+-[0-9]+']\nsources:\n  - files: 'docs/spec.md'\n    heading: { id_pattern: 'US-[A-Z]+-[0-9]+', type: requirement }\n");
    fs::write(&config, text).unwrap();
    let out = run(p, &["show", "US-CAT-001", "--text"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("docs/spec.md:3-6"), "{}", out.stdout);
    assert!(out.stdout.contains("A visitor browses."), "{}", out.stdout);
    assert!(!out.stdout.contains("## Other"), "{}", out.stdout);
    let out = run(p, &["trace", "US-CAT-001"]);
    assert!(out.stdout.contains("a.test.ts:1"), "{}", out.stdout);
    let out = run(p, &["link", "US-CAT-001", "verifies", "US-CAT-001"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("a section of a document"),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read_to_string(p.join("docs/spec.md")).unwrap(), spec);
}

// verifies: REQ-SOURCES-0004.S1
// verifies: REQ-SOURCES-0004.S2
#[test]
fn a_row_has_its_own_history_and_is_compared_between_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    sources_project(p);
    commit_all(p, "first");
    let table = p.join("docs/cat/test-cases.md");
    let text = fs::read_to_string(&table).unwrap();
    fs::write(&table, text.replace("Opens one", "Opens one program")).unwrap();
    commit_all(p, "second row renamed");
    let text = fs::read_to_string(&table).unwrap();
    fs::write(&table, text.replace("Lists programs", "Lists all programs")).unwrap();
    fs::write(
        &table,
        fs::read_to_string(&table).unwrap() + "| TC-CAT-003 | New | US-CAT-001 | P3 |\n",
    )
    .unwrap();
    commit_all(p, "first row renamed, third added");

    let out = run(p, &["history", "TC-CAT-001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("first row renamed"), "{}", out.stdout);
    assert!(out.stdout.contains("first"), "{}", out.stdout);
    assert!(!out.stdout.contains("second row renamed"), "{}", out.stdout);

    let out = run(p, &["diff", "HEAD~2"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("TC-CAT-003"), "{}", out.stdout);
    assert!(out.stdout.contains("TC-CAT-001"), "{}", out.stdout);
    assert!(out.stdout.contains("TC-CAT-002"), "{}", out.stdout);

    let out = run(p, &["show", "TC-CAT-002", "--at", "HEAD~2", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("\"Opens one\""), "{}", out.stdout);
}

// verifies: REQ-TRACE-0010.S1
// verifies: REQ-TRACE-0010.S2
// verifies: REQ-TRACE-0010.S3
#[test]
fn a_test_case_node_covers_the_story_it_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let out = run(p, &["coverage"]);
    assert!(out.stdout.contains("requirements: n/a"), "{}", out.stdout);
    assert!(out.stdout.contains("scenarios:    n/a"), "{}", out.stdout);
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(
        p.join("docs/a.md"),
        "---\nid: US-A-0001\ntype: user-story\n---\n# One\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/b.md"),
        "---\nid: US-A-0002\ntype: user-story\n---\n# Two\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/t.md"),
        "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: US-A-0001\n---\n# Test\n",
    )
    .unwrap();
    let out = run(p, &["coverage"]);
    assert!(
        out.stdout.contains("verified of 2") || out.stdout.contains("1 verified of 2 (50%)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("US-A-0002"), "{}", out.stdout);
    assert_eq!(run(p, &["coverage", "--fail-under", "100"]).code, 1);
    let out = run(p, &["trace", "US-A-0001"]);
    assert!(out.stdout.contains("verified by:"), "{}", out.stdout);
    assert!(out.stdout.contains("docs/t.md"), "{}", out.stdout);
}

// verifies: REQ-FORMAT-0010.S1
// verifies: REQ-FORMAT-0010.S2
#[test]
fn ignore_leaves_files_out_and_an_id_without_a_type_warns() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("docs/_templates")).unwrap();
    fs::write(p.join("docs/_templates/t.md"), "---\nid: ADR-NNNN\n---\n").unwrap();
    fs::write(p.join("docs/old.md"), "---\nid: ADR-0100\n---\n# Old\n").unwrap();
    let out = run(p, &["check", "--json"]);
    assert!(out.stdout.contains("W031"), "{}", out.stdout);
    assert!(out.stdout.contains("_templates"), "{}", out.stdout);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("ignore: ['docs/_templates/**']\n");
    fs::write(&config, text).unwrap();
    let out = run(p, &["check", "--json", "--no-cache"]);
    assert!(!out.stdout.contains("_templates"), "{}", out.stdout);
    assert!(out.stdout.contains("docs/old.md"), "{}", out.stdout);
    assert_eq!(run(p, &["check"]).code, 0, "a warning is not a failure");
}

// verifies: REQ-IDS-0004.S1
// verifies: REQ-IDS-0004.S2
#[test]
fn a_node_with_an_id_of_one_segment_is_shown_and_traced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("ids:\n  THREAT: 'T[0-9]+'\n");
    fs::write(&config, text).unwrap();
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(
        p.join("docs/t.md"),
        "---\nid: T06\ntype: threat\n---\n# Spoofing\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/c.md"),
        "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: T06\n---\n# Test\n",
    )
    .unwrap();
    assert_eq!(run(p, &["check"]).code, 0);
    let out = run(p, &["show", "T06"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("TC-A-0001"), "{}", out.stdout);
    let out = run(p, &["trace", "T06"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("docs/c.md"), "{}", out.stdout);
}

// verifies: REQ-IDS-0005.S1
#[test]
fn an_id_shape_with_node_true_reports_a_link_to_a_missing_node() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("ids:\n  THREAT: { pattern: 'T[0-9]{2}', node: true }\n");
    fs::write(&config, text).unwrap();
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(
        p.join("docs/t.md"),
        "---\nid: T06\ntype: threat\n---\n# Spoofing\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/c.md"),
        "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: [T06, T99]\n---\n# Test\n",
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("T99"), "{}", out.stdout);
    assert!(!out.stdout.contains("T06,"), "{}", out.stdout);
}

// verifies: REQ-TRACE-0010.S4
#[test]
fn trace_json_names_the_node_that_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(
        p.join("docs/a.md"),
        "---\nid: US-A-0001\ntype: user-story\n---\n# One\n",
    )
    .unwrap();
    fs::write(
        p.join("docs/t.md"),
        "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: US-A-0001\n---\n# Test\n",
    )
    .unwrap();
    let out = run(p, &["trace", "US-A-0001", "--json"]);
    let v = json(&out);
    assert_eq!(v["verified_by"][0]["node"], "TC-A-0001", "{v}");
    let out = run(p, &["trace", "US-A-0001"]);
    assert!(
        out.stdout.contains("TC-A-0001 (docs/t.md"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-PROJECT-0004.S5
#[test]
fn init_makes_no_folders_inside_documents_that_are_there() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(p.join("docs/vision.md"), "# Vision\n").unwrap();
    let out = run(p, &["init", "--preset", "standard", "--docs-dir", "docs"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("no empty folders were made"),
        "{}",
        out.stdout
    );
    assert_eq!(fs::read_dir(p.join("docs")).unwrap().count(), 1);
    let out = run(p, &["new", "requirement", "auth", "Sign in"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(p.join("docs/requirements/auth").is_dir());
    assert_eq!(run(p, &["check"]).code, 0);
}

// verifies: REQ-PROJECT-0004.S6
#[test]
fn init_takes_a_folder_with_only_hidden_files_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(p.join("docs/.DS_Store"), "x").unwrap();
    fs::write(p.join("docs/Thumbs.db"), "x").unwrap();
    let out = run(p, &["init", "--preset", "standard", "--docs-dir", "docs"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        !out.stdout.contains("no empty folders were made"),
        "{}",
        out.stdout
    );
    assert!(p.join("docs/requirements").is_dir());
}

// verifies: REQ-IDS-0004.S4
#[test]
fn an_annotation_in_code_may_name_a_one_segment_id() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("oxispec/rules")).unwrap();
    fs::write(
        p.join("oxispec/rules/t06.md"),
        "---\nid: T06\ntype: business-rule\nstatus: accepted\n---\n# T06: Totals round down\n",
    )
    .unwrap();
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(
        p.join("src/a.rs"),
        "// spec: T06\nfn total() {}\n// verifies: T06\nfn t() {}\n",
    )
    .unwrap();
    let config = p.join(".oxispec/config.yaml");
    let before = fs::read_to_string(&config).unwrap();
    // Without the pattern, `T06` is not an ID and the node is not valid,
    // so only look at what the scanner reads.
    let out = run(p, &["trace", "T06"]);
    assert!(!out.stdout.contains("src/a.rs"), "{}", out.stdout);
    fs::write(
        &config,
        format!("{before}ids:\n  T: {{ pattern: 'T[0-9]+', node: true }}\n"),
    )
    .unwrap();
    let out = run(p, &["trace", "T06"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("src/a.rs:1"), "{}", out.stdout);
    assert!(out.stdout.contains("src/a.rs:3"), "{}", out.stdout);
}

const JOURNEY: &str =
    "---\nid: CJ-SHOP-0001\ntype: customer-journey\nstatus: wip\n---\n# CJ-SHOP-0001: Buy a gift\n";
const JOURNEY_TYPE: &str = "types:\n  customer-journey:\n    description: The steps a customer takes\n    statuses: [draft, mapped]\n    fields: [owner]\n";

fn journey_project(p: &Path) -> String {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("oxispec/journeys")).unwrap();
    fs::write(p.join("oxispec/journeys/j1.md"), JOURNEY).unwrap();
    fs::read_to_string(p.join(".oxispec/config.yaml")).unwrap()
}

// verifies: REQ-TYPES-0003.S1
// verifies: REQ-TYPES-0003.S2
#[test]
fn a_declared_type_is_known_and_its_statuses_and_fields_warn() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let before = journey_project(p);
    let out = run(p, &["check"]);
    assert!(out.stdout.contains("W001"), "{}", out.stdout);
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{before}{JOURNEY_TYPE}"),
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(!out.stdout.contains("W001"), "{}", out.stdout);
    assert!(out.stdout.contains("W032"), "{}", out.stdout);
    assert!(out.stdout.contains("W033"), "{}", out.stdout);
    fs::write(
        p.join("oxispec/journeys/j1.md"),
        JOURNEY.replace("status: wip", "status: mapped\nowner: ana"),
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert!(
        out.stdout.contains("0 errors, 0 warnings"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-TYPES-0003.S3
#[test]
fn a_declared_type_that_is_not_valid_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let before = journey_project(p);
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{before}types:\n  Bad_Name: {{}}\n  epic: {{}}\n"),
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("type `Bad_Name`"), "{}", out.stdout);
    assert!(
        out.stdout.contains("type `epic` is a built-in type"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-TYPES-0003.S4
#[test]
fn a_rule_and_formats_list_may_name_a_declared_type() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let before = journey_project(p);
    let rule = "compliance:\n  rules:\n    - id: journeys-signed\n      type: customer-journey\n      signoff: true\n";
    fs::write(p.join(".oxispec/config.yaml"), format!("{before}{rule}")).unwrap();
    let out = run(p, &["check"]);
    assert!(out.stdout.contains("unknown type"), "{}", out.stdout);
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{before}{rule}{JOURNEY_TYPE}"),
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert!(!out.stdout.contains("unknown type"), "{}", out.stdout);
    let out = run(p, &["formats", "list"]);
    assert!(
        out.stdout.contains(
            "customer-journey   The steps a customer takes (statuses: draft, mapped; fields: owner)"
        ),
        "{}",
        out.stdout
    );
    let out = run(p, &["formats", "list", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["declared_types"][0]["type"], "customer-journey");
}

// verifies: REQ-TYPES-0003.S5
#[test]
fn a_revision_is_read_with_the_declared_types_of_now() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    let before = journey_project(p);
    fs::write(
        p.join(".oxispec/config.yaml"),
        format!("{before}{JOURNEY_TYPE}"),
    )
    .unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "init"]);
    let out = run(p, &["diff", "HEAD"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("0 new, 0 fixed"), "{}", out.stdout);
}

fn cart_project(p: &Path) {
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("oxispec/stories")).unwrap();
    fs::write(
        p.join("oxispec/stories/us.md"),
        "---\nid: US-CART-0003\ntype: user-story\nstatus: accepted\n---\n# US-CART-0003: Remove an item\n",
    )
    .unwrap();
}

// verifies: REQ-TESTCASE-0001.S1
// verifies: REQ-TESTCASE-0001.S2
#[test]
fn new_test_case_writes_steps_and_a_verifies_link() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    cart_project(p);
    let out = run(
        p,
        &[
            "new",
            "test-case",
            "Remove an item",
            "--verifies",
            "US-CART-0003",
            "--priority",
            "high",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("TC-CART-0001"), "{}", out.stdout);
    let text =
        fs::read_to_string(p.join("oxispec/test-cases/cart-0001-remove-an-item.md")).unwrap();
    for part in [
        "type: test-case",
        "status: draft",
        "automation: manual",
        "priority: high",
        "verifies: [US-CART-0003]",
        "## Preconditions",
        "## Steps",
        "## Expected result",
        "## Test data",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    let out = run(p, &["check"]);
    assert!(
        out.stdout.contains("0 errors, 0 warnings"),
        "{}",
        out.stdout
    );
    let out = run(p, &["new", "test-case", "X", "--verifies", "US-NOPE-0001"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("US-NOPE-0001"), "{}", out.stderr);
    let out = run(p, &["new", "test-case", "X", "--automation", "sometimes"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("manual, automated, planned"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read_dir(p.join("oxispec/test-cases")).unwrap().count(),
        1
    );
}

// verifies: REQ-TESTCASE-0001.S3
// verifies: REQ-TESTCASE-0001.S4
#[test]
fn the_steps_profile_and_a_priority_that_is_a_number() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    cart_project(p);
    let out = run(p, &["formats", "list"]);
    assert!(out.stdout.contains("steps"), "{}", out.stdout);
    let out = run(
        p,
        &[
            "new",
            "test-case",
            "Via profile",
            "--verifies",
            "US-CART-0003",
            "--format",
            "steps",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let path = p.join("oxispec/test-cases/cart-0001-via-profile.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("## Expected result"), "{text}");
    fs::write(
        &path,
        text.replace("automation: manual", "automation: manual\npriority: 1"),
    )
    .unwrap();
    let out = run(p, &["show", "TC-CART-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("priority: 1"), "{}", out.stdout);
}

// verifies: REQ-TESTCASE-0002.S1
// verifies: REQ-TESTCASE-0002.S2
#[test]
fn a_test_case_that_verifies_nothing_or_has_an_unknown_automation_warns() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    cart_project(p);
    fs::create_dir_all(p.join("oxispec/test-cases")).unwrap();
    fs::write(
        p.join("oxispec/test-cases/a.md"),
        "---\nid: TC-CART-0001\ntype: test-case\nstatus: ready\nautomation: sometimes\n---\n# TC-CART-0001: A\n",
    )
    .unwrap();
    fs::write(
        p.join("oxispec/test-cases/b.md"),
        "---\nid: TC-CART-0002\ntype: test-case\nstatus: retired\n---\n# TC-CART-0002: B\n",
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stdout.matches("W034").count(), 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("TC-CART-0001 verifies nothing"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("W037"), "{}", out.stdout);
}

// verifies: REQ-TESTCASE-0002.S3
#[test]
fn coverage_compares_automation_with_the_tests_in_code() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    cart_project(p);
    for (title, automation) in [("Named", "manual"), ("Not named", "automated")] {
        let out = run(
            p,
            &[
                "new",
                "test-case",
                title,
                "--verifies",
                "US-CART-0003",
                "--automation",
                automation,
            ],
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(p.join("src/a.rs"), "// verifies: TC-CART-0001\nfn t() {}\n").unwrap();
    let out = run(p, &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("W036") && out.stdout.contains("TC-CART-0001"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("W035") && out.stdout.contains("TC-CART-0002"),
        "{}",
        out.stdout
    );
}

// verifies: REQ-TESTCASE-0003.S1
// verifies: REQ-TESTCASE-0003.S2
// verifies: REQ-TESTCASE-0003.S3
#[test]
fn a_test_case_passes_its_state_to_what_it_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    cart_project(p);
    let out = run(
        p,
        &[
            "new",
            "test-case",
            "Remove an item",
            "--verifies",
            "US-CART-0003",
            "--automation",
            "automated",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    fs::create_dir_all(p.join("src")).unwrap();
    fs::write(
        p.join("src/a.rs"),
        "#[test]\n// verifies: TC-CART-0001\nfn remove_item() {}\n",
    )
    .unwrap();
    let out = run(p, &["trace", "TC-CART-0001"]);
    assert!(out.stdout.contains("state: not run"), "{}", out.stdout);

    fs::write(
        p.join("pass.xml"),
        "<testsuite name=\"s\"><testcase classname=\"a\" name=\"remove_item\"/></testsuite>\n",
    )
    .unwrap();
    assert_eq!(run(p, &["results", "import", "pass.xml"]).code, 0);
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("passing stories, use cases, rules, statements: 1 of 1"),
        "{}",
        out.stdout
    );
    let out = run(p, &["trace", "US-CART-0003"]);
    assert!(
        out.stdout.contains("TC-CART-0001") && out.stdout.contains("passed"),
        "{}",
        out.stdout
    );
    let out = run(p, &["trace", "US-CART-0003", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["test_cases"][0]["state"], "passed");

    fs::write(
        p.join("fail.xml"),
        "<testsuite name=\"s\"><testcase classname=\"a\" name=\"remove_item\"><failure/></testcase></testsuite>\n",
    )
    .unwrap();
    assert_eq!(
        run(p, &["results", "import", "fail.xml", "--replace"]).code,
        0
    );
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("failing:\n  US-CART-0003"),
        "{}",
        out.stdout
    );
    let out = run(p, &["trace", "TC-CART-0001"]);
    assert!(out.stdout.contains("state: failed"), "{}", out.stdout);
}

/// A project with a story, two test cases that verify it (one automated) and a plan that covers it.
fn run_project(p: &Path) {
    git(p, &["init", "-q"]);
    cart_project(p);
    for (title, automation) in [("Remove an item", "manual"), ("In code", "automated")] {
        let out = run(
            p,
            &[
                "new",
                "test-case",
                title,
                "--verifies",
                "US-CART-0003",
                "--automation",
                automation,
            ],
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    assert_eq!(run(p, &["new", "test-plan", "Checkout"]).code, 0);
    let plan = fs::read_dir(p.join("oxispec/test-plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(&plan).unwrap();
    fs::write(&plan, text.replace("covers: []", "covers: [US-CART-0003]")).unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "start"]);
}

fn the_run(p: &Path) -> (String, std::path::PathBuf) {
    let entry = fs::read_dir(p.join("oxispec/test-runs"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let id = entry
        .file_name()
        .to_string_lossy()
        .trim_end_matches(".md")
        .to_ascii_uppercase();
    (id, entry.path())
}

/// The project of `run_project` with a third test case of the story, one blocked and one passed
/// in a run of the plan.
fn plan_with_results(p: &Path) -> String {
    run_project(p);
    assert_eq!(
        run(
            p,
            &["new", "test-case", "Pay", "--verifies", "US-CART-0003"]
        )
        .code,
        0
    );
    assert_eq!(
        run(
            p,
            &["test-run", "start", "--plan", "TP-0001", "--by", "Ana"]
        )
        .code,
        0
    );
    let (id, _) = the_run(p);
    let first = run(p, &["test-run", "record", &id, "TC-CART-0001", "passed"]);
    assert_eq!(first.code, 0, "{id}: {}", first.stderr);
    let out = run(
        p,
        &[
            "test-run",
            "record",
            &id,
            "TC-CART-0003",
            "blocked",
            "--note",
            "no sandbox",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    id
}

// verifies: REQ-TESTCASE-0004.S1
#[test]
fn a_plan_lists_its_test_cases_with_their_states() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let id = plan_with_results(p);
    let out = run(p, &["test-plan", "TP-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    for part in [
        "test cases: 1 passed, 0 failed, 1 blocked, 1 not run",
        "    US-CART-0003",
        "TC-CART-0001  Remove an item  passed",
        "TC-CART-0002  In code  not run  (automated)",
        "TC-CART-0003  Pay  blocked",
        &id,
    ] {
        assert!(out.stdout.contains(part), "{part} in {}", out.stdout);
    }
    let out = run(p, &["test-plan", "TP-0001", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["plans"][0]["test_cases"]["counts"]["blocked"], 1);
    assert_eq!(v["plans"][0]["test_cases"]["runs"][0]["id"], id.as_str());
}

// verifies: REQ-TESTCASE-0007.S1
#[test]
fn the_site_shows_test_case_states_and_the_table_of_a_plan() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let id = plan_with_results(p);
    let out = run(p, &["site", "--out", "site"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let plan = fs::read_to_string(p.join("site/TP-0001.html")).unwrap();
    for part in [
        "1 passed, 0 failed, 1 blocked, 1 not run",
        "US-CART-0003",
        "TC-CART-0001",
        "TC-CART-0002",
        ">not run<",
        ">passed<",
    ] {
        assert!(plan.contains(part), "{part} in {plan}");
    }
    let case = fs::read_to_string(p.join("site/TC-CART-0001.html")).unwrap();
    assert!(
        case.contains(&format!("state: passed (run {id})")),
        "{case}"
    );
}

// verifies: REQ-TESTCASE-0006.S1
// verifies: REQ-TESTCASE-0006.S2
#[test]
fn test_cases_are_listed_by_state_automation_and_plan() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    plan_with_results(p);
    let out = run(
        p,
        &[
            "test-case",
            "list",
            "--state",
            "not-run",
            "--automation",
            "automated",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("TC-CART-0002") && out.stdout.contains("automated"),
        "{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("TC-CART-0001") && !out.stdout.contains("TC-CART-0003"),
        "{}",
        out.stdout
    );
    let out = run(p, &["test-case", "list", "--plan", "TP-0001", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["test_cases"].as_array().unwrap().len(), 3);
    let out = run(p, &["test-case", "list", "--state", "bogus"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("not-run"), "{}", out.stderr);
}

// verifies: REQ-TESTCASE-0005.S1
// verifies: REQ-TESTCASE-0005.S2
#[test]
fn an_approved_plan_gates_a_release_on_its_test_cases() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    plan_with_results(p);
    assert_eq!(run(p, &["modules", "add", "releases"]).code, 0);
    let plan = fs::read_dir(p.join("oxispec/test-plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(&plan).unwrap();
    fs::write(&plan, text.replace("status: draft", "status: approved")).unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "approved"]);
    assert_eq!(run(p, &["release", "prepare", "0.1.0"]).code, 0);
    let out = run(p, &["release", "check", "0.1.0"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("FAIL test-cases-run") && out.stdout.contains("TC-CART-0002 (not run)"),
        "{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("TC-CART-0003 ("),
        "blocked with a note: {}",
        out.stdout
    );

    let config = p.join(".oxispec/config.yaml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}test_cases:\n  gate: warn\n")).unwrap();
    let out = run(p, &["release", "check", "0.1.0"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.contains("warn test-cases-run"), "{}", out.stdout);
}

// verifies: REQ-TESTRUN-0003.S1
#[test]
fn a_run_is_readable_whatever_its_name_and_environment_look_like() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run_project(p);
    let out = run(
        p,
        &[
            "test-run",
            "start",
            "--plan",
            "TP-0001",
            "--by",
            "Ana: QA #2",
            "--environment",
            "12e4567",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let (id, _) = the_run(p);
    let out = run(p, &["test-run", "record", &id, "TC-CART-0001", "passed"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
}

// verifies: REQ-TESTRUN-0003.S2
// verifies: REQ-TESTRUN-0001.S1
#[test]
fn a_run_is_started_from_a_plan_and_closed_when_done() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run_project(p);
    let out = run(
        p,
        &[
            "test-run",
            "start",
            "--plan",
            "TP-0001",
            "--by",
            "Ana",
            "--environment",
            "staging",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let (id, path) = the_run(p);
    assert!(id.starts_with("RUN-") && id.ends_with("-01"), "{id}");
    let text = fs::read_to_string(&path).unwrap();
    for part in [
        "status: running",
        "run_by: Ana",
        "environment: staging",
        "runs: [TP-0001]",
        "| TC-CART-0001 | | | |",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(
        !text.contains("TC-CART-0002"),
        "an automated test case: {text}"
    );
    let out = run(p, &["check"]);
    assert!(
        out.stdout.contains("0 errors, 0 warnings"),
        "{}",
        out.stdout
    );
    assert_eq!(run(p, &["test-run", "done", &id]).code, 0);
    assert!(fs::read_to_string(&path).unwrap().contains("status: done"));
    let out = run(p, &["test-run", "record", &id, "TC-CART-0001", "passed"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("is done"), "{}", out.stderr);
}

// verifies: REQ-TESTRUN-0002.S1
// verifies: REQ-TESTRUN-0002.S2
// verifies: REQ-TESTRUN-0002.S3
#[test]
fn a_manual_result_passes_on_until_what_it_tested_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run_project(p);
    assert_eq!(run(p, &["test-run", "start", "--by", "Ana"]).code, 0);
    let (id, _) = the_run(p);
    let out = run(p, &["test-run", "record", &id, "TC-CART-0001", "passed"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = run(p, &["trace", "TC-CART-0001"]);
    assert!(
        out.stdout.contains(&format!("state: passed (run {id})")),
        "{}",
        out.stdout
    );
    let out = run(p, &["coverage", "--require-pass"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("passing stories, use cases, rules, statements: 1 of 1"),
        "{}",
        out.stdout
    );

    let out = run(p, &["test-run", "record", &id, "TC-CART-0001", "blocked"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("--note"), "{}", out.stderr);
    let out = run(
        p,
        &[
            "test-run",
            "record",
            &id,
            "TC-CART-0001",
            "blocked",
            "--note",
            "no sandbox",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = run(p, &["trace", "TC-CART-0001"]);
    assert!(
        out.stdout.contains("state: blocked") && out.stdout.contains("no sandbox"),
        "{}",
        out.stdout
    );

    let case = p.join("oxispec/test-cases/cart-0001-remove-an-item.md");
    let text = fs::read_to_string(&case).unwrap();
    fs::write(&case, format!("{text}\nA step added later.\n")).unwrap();
    let out = run(p, &["trace", "TC-CART-0001"]);
    assert!(out.stdout.contains("state: not run"), "{}", out.stdout);
    assert!(out.stdout.contains("is old"), "{}", out.stdout);
}

// verifies: REQ-TESTRUN-0001.S2
#[test]
fn check_reads_a_run_that_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run_project(p);
    fs::create_dir_all(p.join("oxispec/test-runs")).unwrap();
    fs::write(
        p.join("oxispec/test-runs/run-1.md"),
        "---\nid: RUN-2026-12-09-01\ntype: test-run\nstatus: running\n---\n# RUN-2026-12-09-01: x\n\n| Test case | Result | Note | Hash |\n|---|---|---|---|\n| TC-NOPE-0001 | maybe | | |\n",
    )
    .unwrap();
    let out = run(p, &["check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    for code in ["E043", "E045", "E046"] {
        assert!(out.stdout.contains(code), "{code} in {}", out.stdout);
    }
    assert!(out.stdout.contains("run-1.md:10"), "{}", out.stdout);
}

// verifies: REQ-TESTRUN-0004.S1
#[test]
fn a_done_run_that_is_rewritten_warns_in_diff() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run_project(p);
    assert_eq!(run(p, &["test-run", "start", "--by", "Ana"]).code, 0);
    let (id, path) = the_run(p);
    assert_eq!(
        run(
            p,
            &[
                "test-run",
                "record",
                &id,
                "TC-CART-0001",
                "failed",
                "--note",
                "x"
            ]
        )
        .code,
        0
    );
    assert_eq!(run(p, &["test-run", "done", &id]).code, 0);
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "run"]);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("| failed |", "| passed |")).unwrap();
    let out = run(p, &["diff", "HEAD"]);
    assert!(out.stdout.contains("W038"), "{}", out.stdout);
}

// verifies: REQ-TRACE-0002.S4
#[test]
fn coverage_knows_the_status_of_a_story_without_requirements() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    fs::create_dir_all(p.join("docs")).unwrap();
    fs::write(
        p.join("docs/a.md"),
        "---\nid: US-A-0001\ntype: user-story\nstatus: Draft\n---\n# One\n",
    )
    .unwrap();
    let out = run(p, &["coverage", "--status", "draft"]);
    assert!(!out.stderr.contains("has the status"), "{}", out.stderr);
    let out = run(p, &["coverage", "--status", "accepted"]);
    assert!(
        out.stderr.contains("statuses in use: Draft"),
        "{}",
        out.stderr
    );
}

/// An embedding command that is a shell script, and a settings file that names it.
#[cfg(unix)]
fn toy_embedder(dir: &Path, fail: bool) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("embed.sh");
    let body = if fail {
        "#!/bin/sh\ncat >/dev/null\nexit 3\n".to_string()
    } else {
        r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":"\([0-9]*\)".*/\1/')
  a=0; b=0
  case "$line" in *refund*|*money*) a=5;; esac
  case "$line" in *session*|*login*) b=5;; esac
  printf '{"id":"%s","vector":[%s,%s,1]}\n' "$id" "$a" "$b"
done
"#
        .to_string()
    };
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let settings = dir.join("settings.yaml");
    fs::write(
        &settings,
        format!(
            "embedding:\n  command: [\"{}\"]\n  model: toy\n",
            script.display()
        ),
    )
    .unwrap();
    settings
}

#[cfg(unix)]
fn run_with_settings(dir: &Path, settings: &Path, args: &[&str]) -> Out {
    let o = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(args)
        .current_dir(dir)
        .env("OXISPEC_USER_CONFIG", settings)
        .output()
        .expect("binary runs");
    Out {
        code: o.status.code().expect("exit code"),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

// verifies: REQ-SEARCH-0008.S1
// verifies: REQ-SEARCH-0008.S2
#[cfg(unix)]
#[test]
fn vectors_are_made_on_request_and_a_search_then_finds_by_meaning() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "none"]).code,
        0
    );
    fs::create_dir_all(p.join("oxispec/notes")).unwrap();
    fs::write(
        p.join("oxispec/notes/a.md"),
        "# Payments\n\nThe money goes back to the card.\n",
    )
    .unwrap();
    fs::write(
        p.join("oxispec/notes/b.md"),
        "# Access\n\nA login ends the session.\n",
    )
    .unwrap();
    let tools = tempfile::tempdir().unwrap();
    let settings = toy_embedder(tools.path(), false);

    let out = run_with_settings(p, &settings, &["search", "refund", "--json"]);
    assert_eq!(
        json(&out)["hits"].as_array().unwrap().len(),
        0,
        "{}",
        out.stdout
    );
    assert!(
        !p.join(".oxispec/cache/vectors").exists(),
        "a search makes no vectors"
    );

    let out = run_with_settings(p, &settings, &["index", "--vectors", "--dry-run"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("2 of 2 sections"), "{}", out.stdout);
    assert!(!p.join(".oxispec/cache/vectors").exists());

    let out = run_with_settings(p, &settings, &["index", "--vectors"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("made 2 vectors"), "{}", out.stdout);
    let out = run_with_settings(p, &settings, &["search", "refund", "--json"]);
    let v = json(&out);
    assert_eq!(v["hits"][0]["path"], "oxispec/notes/a.md", "{v}");
    assert_eq!(v["hits"][0]["semantic"], true, "{v}");
    // Without the user's settings, or with --no-vectors, only words are used.
    let out = run(p, &["search", "refund", "--json"]);
    assert_eq!(json(&out)["hits"].as_array().unwrap().len(), 0);
    let out = run_with_settings(
        p,
        &settings,
        &["search", "refund", "--no-vectors", "--json"],
    );
    assert_eq!(json(&out)["hits"].as_array().unwrap().len(), 0);
}

// verifies: REQ-SEARCH-0008.S4
// verifies: REQ-SEARCH-0008.S5
#[cfg(unix)]
#[test]
fn a_command_that_fails_keeps_the_search_by_words_working() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        run(p, &["init", "--preset", "standard", "--agents", "none"]).code,
        0
    );
    fs::create_dir_all(p.join("oxispec/notes")).unwrap();
    fs::write(
        p.join("oxispec/notes/a.md"),
        "# Payments\n\nThe money goes back.\n",
    )
    .unwrap();
    let tools = tempfile::tempdir().unwrap();
    let good = toy_embedder(tools.path(), false);
    assert_eq!(run_with_settings(p, &good, &["index", "--vectors"]).code, 0);
    let bad_dir = tempfile::tempdir().unwrap();
    let bad = toy_embedder(bad_dir.path(), true);
    // The vectors of the good embedder are not the bad one's: a search with the bad one has none.
    let out = run_with_settings(p, &bad, &["index", "--vectors"]);
    assert_ne!(out.code, 0, "{}", out.stdout);
    assert!(out.stderr.contains("embedding command"), "{}", out.stderr);
    // The same command name with a model that has vectors, failing at query time, warns.
    let out = run_with_settings(p, &bad, &["search", "money", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(
        json(&out)["hits"][0]["path"],
        "oxispec/notes/a.md",
        "{}",
        out.stdout
    );
    // A command in the project's own config is not read.
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("embedding:\n  command: [\"/bin/true\"]\n");
    fs::write(&config, text).unwrap();
    // No command at all with `index --vectors` says what to set.
    let out = run(p, &["index", "--vectors"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr.contains("no embedding command"),
        "{}",
        out.stderr
    );
}

// verifies: REQ-SEARCH-0004.S4
#[test]
fn a_requirement_with_no_domain_is_listed_and_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let root = p.join("oxispec/requirements");
    fs::create_dir_all(root.join("billing")).unwrap();
    for (file, id) in [("a.md", "REQ-0003"), ("billing/b.md", "REQ-0004")] {
        fs::write(
            root.join(file),
            format!(
                "---\nid: {id}\ntype: requirement\n---\n### Requirement: {id}\nThe system SHALL.\n"
            ),
        )
        .unwrap();
    }
    let v = json(&run(p, &["read", "--json"]));
    assert_eq!(
        v["functionalities"],
        serde_json::json!([
            {"name": "billing", "domain": null, "requirements": 1},
            {"name": "requirements", "domain": null, "requirements": 1},
        ])
    );
    for (name, id) in [("billing", "REQ-0004"), ("requirements", "REQ-0003")] {
        let v = json(&run(p, &["read", name, "--json"]));
        assert_eq!(v["requirements"][0]["id"], id);
        assert_eq!(v["requirements"].as_array().unwrap().len(), 1);
    }
    let out = run(p, &["read"]);
    assert!(!out.stdout.contains("REQ-null"), "{}", out.stdout);
    assert!(out.stdout.contains("billing"), "{}", out.stdout);
}

// verifies: REQ-SEARCH-0004.S5
#[test]
fn read_json_has_each_scenario_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let folder = p.join("oxispec/requirements/auth");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("a.md"),
        "---\r\nid: REQ-AUTH-0001\r\ntype: requirement\r\n---\r\n### Requirement: Sessions end\r\nThe system SHALL end idle sessions.\r\n\r\n#### Scenario: Idle admin {#S1}\r\n- **WHEN** 15 minutes pass\r\n- **THEN** the session ends\r\n\r\n```gherkin\r\nScenario: Active user\r\n  Given a click\r\n```\r\n",
    )
    .unwrap();
    let v = json(&run(p, &["read", "auth", "--json"]));
    assert_eq!(
        v["requirements"][0]["blocks"],
        serde_json::json!([{
            "name": "Sessions end",
            "statement": "The system SHALL end idle sessions.",
            "scenarios": [
                {"name": "Idle admin", "anchor": "S1",
                 "text": "- **WHEN** 15 minutes pass\n- **THEN** the session ends"},
                {"name": "Active user", "anchor": null, "text": "Given a click"},
            ],
        }])
    );
    // The fields that were there stay as they were.
    assert_eq!(v["requirements"][0]["scenarios"], serde_json::json!(["S1"]));
}

// verifies: REQ-EXPORT-0001.S1
#[test]
fn export_writes_every_node_with_its_links() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    assert_eq!(
        run(p, &["link", "REQ-AUTH-0001", "decided-by", "ADR-0001"]).code,
        0
    );
    let out = run(p, &["export", "--format", "json"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v = json(&out);
    assert!(v["schema_version"].is_number() || v["schema_version"].is_string());
    let nodes = v["nodes"].as_array().unwrap();
    let ids: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["ADR-0001", "REQ-AUTH-0001", "REQ-AUTH-0002"]);
    let requirement = &nodes[1];
    assert_eq!(requirement["type"], "requirement");
    assert_eq!(requirement["title"], "Admin session timeout");
    assert_eq!(requirement["links"]["decided-by"][0], "ADR-0001");
    assert!(
        requirement["path"]
            .as_str()
            .unwrap()
            .ends_with("admin-session-timeout.md")
    );
    let decision = &nodes[0];
    assert_eq!(decision["incoming"][0]["id"], "REQ-AUTH-0001");
    assert_eq!(decision["incoming"][0]["kind"], "decided-by");
    // The fields of the front matter are there, and what a node does not have is not.
    assert!(requirement["status"].is_string());
    assert!(requirement.get("approved_by").is_none(), "{requirement}");
    assert!(requirement.get("body_hash").is_none());
}

// verifies: REQ-EXPORT-0001.S2
#[test]
fn export_has_the_text_and_each_requirement_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, &["init", "--preset", "standard"]).code, 0);
    let folder = p.join("oxispec/requirements/auth");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("a.md"),
        "---\nid: REQ-AUTH-0001\ntype: requirement\nstatus: accepted\n---\n### Requirement: Sessions end\nThe system SHALL end idle sessions.\n\n#### Scenario: Idle admin {#S1}\n- **WHEN** 15 minutes pass\n- **THEN** the session ends\n",
    )
    .unwrap();
    assert_eq!(run(p, &["new", "adr", "Use Postgres"]).code, 0);
    let v = json(&run(p, &["export"]));
    let nodes = v["nodes"].as_array().unwrap();
    let requirement = nodes.iter().find(|n| n["id"] == "REQ-AUTH-0001").unwrap();
    let text = requirement["text"].as_str().unwrap();
    assert!(text.starts_with("### Requirement: Sessions end"), "{text}");
    assert!(!text.contains("status: accepted"), "{text}");
    let read = json(&run(p, &["read", "auth", "--json"]));
    assert_eq!(requirement["blocks"], read["requirements"][0]["blocks"]);
    let decision = nodes.iter().find(|n| n["id"] == "ADR-0001").unwrap();
    assert_eq!(decision["blocks"], serde_json::json!([]));
}

// verifies: REQ-EXPORT-0002.S1
#[test]
fn export_takes_ids_a_type_and_a_functionality() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    fs::write(
        p.join("oxispec/requirements/auth/aliased.md"),
        "---\nid: REQ-AUTH-0003\ntype: requirement\nstatus: accepted\naliases: [CAR-1]\n---\n### Requirement: Aliased\nThe system SHALL answer.\n",
    )
    .unwrap();
    let ids = |args: &[&str]| -> Vec<String> {
        let out = run(p, args);
        assert_eq!(out.code, 0, "{}", out.stderr);
        json(&out)["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        ids(&["export", "REQ-AUTH-0002", "ADR-0001"]),
        ["ADR-0001", "REQ-AUTH-0002"]
    );
    assert_eq!(ids(&["export", "--type", "adr"]), ["ADR-0001"]);
    assert_eq!(
        ids(&["export", "--functionality", "AUTH"]),
        ["REQ-AUTH-0001", "REQ-AUTH-0002", "REQ-AUTH-0003"]
    );
    assert_eq!(
        ids(&["export", "--functionality", "auth", "--type", "requirement"]),
        ["REQ-AUTH-0001", "REQ-AUTH-0002", "REQ-AUTH-0003"]
    );
    // A node asked for by an alias is exported under its own ID.
    assert_eq!(ids(&["export", "CAR-1"]), ["REQ-AUTH-0003"]);
}

// verifies: REQ-EXPORT-0002.S2
#[test]
fn export_refuses_a_choice_that_selects_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let out = run(p, &["export", "REQ-NOPE-0001"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("REQ-NOPE-0001"), "{}", out.stderr);
    assert!(out.stdout.is_empty(), "{}", out.stdout);
    let out = run(p, &["export", "--type", "risk"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("risk"), "{}", out.stderr);
    let out = run(p, &["export", "--functionality", "billing"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("billing"), "{}", out.stderr);
    assert!(out.stderr.contains("auth"), "{}", out.stderr);
    // Only the formats that are built are taken.
    let out = run(p, &["export", "--format", "docx"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("docx"), "{}", out.stderr);
    assert!(out.stdout.is_empty(), "{}", out.stdout);
}

// verifies: REQ-EXPORT-0003.S1
#[test]
fn export_with_the_trace_has_the_code_and_the_tests() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    trace_project(p);
    let find = |v: &serde_json::Value| {
        v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "REQ-AUTH-0001")
            .unwrap()
            .clone()
    };
    let with = find(&json(&run(p, &["export", "--with-trace"])));
    assert_eq!(with["code"][0]["path"], "src/auth.rs");
    assert_eq!(with["code"][0]["line"], 3);
    assert_eq!(with["tests"][0]["path"], "tests/auth.rs");
    assert_eq!(with["tests"][0]["target"], "REQ-AUTH-0001.S1");
    let without = find(&json(&run(p, &["export"])));
    assert!(without.get("code").is_none(), "{without}");
    assert!(without.get("tests").is_none(), "{without}");
}

// verifies: REQ-EXPORT-0003.S2
#[test]
fn export_goes_to_a_file_or_to_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let out = run(p, &["export", "--out", "out/docs/project.json"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout.trim(), "out/docs/project.json");
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(p.join("out/docs/project.json")).unwrap())
            .unwrap();
    assert_eq!(written, json(&run(p, &["export"])));
}

/// A running `oxispec web`: the server, and the token in the address it printed.
struct WebServer {
    server: HttpServer,
    token: String,
    url: String,
}

fn start_web(p: &Path) -> WebServer {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxispec"))
        .args(["web", "--listen", "127.0.0.1:0"])
        .current_dir(p)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let url = line.trim().to_string();
    let rest = url
        .strip_prefix("http://")
        .unwrap_or_else(|| panic!("no address in {line:?}"));
    let (addr, token) = rest.split_once("/#token=").expect("a token after #");
    WebServer {
        token: token.to_string(),
        url: url.clone(),
        server: HttpServer {
            child,
            addr: addr.to_string(),
        },
    }
}

/// One HTTP/1.1 request that gives back the status, the headers (names in lower case) and the body.
fn http_full(
    server: &HttpServer,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (u16, String, String) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(&server.addr).unwrap();
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        request += &format!("Host: {}\r\n", server.addr);
    }
    for (k, v) in headers {
        request += &format!("{k}: {v}\r\n");
    }
    request += "Content-Length: 0\r\n\r\n";
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(raw.len(), |i| i + 4);
    let head = String::from_utf8_lossy(&raw[..split.saturating_sub(4)]).into_owned();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let mut body = raw[split..].to_vec();
    // A long body comes in chunks, and a chunk can end inside a character: undo the chunks
    // on the bytes, and only then read the text.
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        body = unchunk(&body);
    }
    (
        status,
        head.to_ascii_lowercase(),
        String::from_utf8_lossy(&body).into_owned(),
    )
}

/// The bytes of a body sent with `Transfer-Encoding: chunked`.
fn unchunk(mut rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(end) = rest.windows(2).position(|w| w == b"\r\n") {
        let size = usize::from_str_radix(
            std::str::from_utf8(&rest[..end])
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .trim(),
            16,
        )
        .unwrap();
        if size == 0 {
            break;
        }
        out.extend_from_slice(&rest[end + 2..end + 2 + size]);
        rest = &rest[end + 2 + size + 2..];
    }
    out
}

/// The path of the script and of the style sheet that the page of the app names.
fn assets_of(page: &str) -> (String, String) {
    let find = |marker: &str| {
        let start = page
            .find(marker)
            .unwrap_or_else(|| panic!("{marker} in {page}"))
            + marker.len();
        let rest = &page[start..];
        let path = &rest[..rest.find('"').unwrap()];
        format!("/assets/{path}")
    };
    (find("src=\"./assets/"), find("href=\"./assets/"))
}

fn set_web_config(p: &Path, lines: &str) {
    let config = p.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str(lines);
    fs::write(config, text).unwrap();
}

// verifies: REQ-WEB-0005.S1
#[test]
fn web_opens_with_a_token_that_is_written_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let web = start_web(p);
    assert!(web.token.starts_with("oxs_"), "{}", web.url);

    let (status, tree) = api_get(&web.server, &web.token, "/api/v1/tree");
    assert_eq!(status, 200, "{tree}");
    assert_eq!(tree["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(http(&web.server, "GET", "/api/v1/tree", &[], "").0, 401);
    let other = format!("oxs_{}", "0".repeat(64));
    assert_eq!(api_get(&web.server, &other, "/api/v1/tree").0, 401);

    // Nothing of the token is on disk, and the project has no tokens.
    assert!(!p.join(".oxispec/server/tokens.json").exists());
    let audit = fs::read_to_string(p.join(".oxispec/server/audit.jsonl")).unwrap();
    assert!(audit.contains("\"principal\":\"web\""), "{audit}");
    let mut found = Vec::new();
    let mut stack = vec![p.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if fs::read_to_string(&path).is_ok_and(|t| t.contains(&web.token)) {
                found.push(path);
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}

// verifies: REQ-WEB-0005.S2
#[test]
fn web_listens_on_this_machine_only() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    for listen in ["0.0.0.0:0", "192.0.2.1:7979"] {
        let out = run(p, &["web", "--listen", listen]);
        assert_eq!(out.code, 2, "{listen}: {}", out.stdout);
        assert!(out.stderr.contains("this machine only"), "{}", out.stderr);
        assert!(out.stderr.contains("oxispec serve"), "{}", out.stderr);
        assert!(out.stdout.is_empty(), "{}", out.stdout);
    }
}

// verifies: REQ-WEB-0006.S1
#[test]
fn the_server_hosts_the_files_of_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let web = start_web(p);
    let (status, head, page) = http_full(&web.server, "GET", "/", &[]);
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/html"), "{head}");
    assert!(head.contains("cache-control: no-cache"), "{head}");
    assert!(page.contains("<div id=\"root\">"), "{page}");
    let (script, style) = assets_of(&page);

    let (status, head, body) = http_full(&web.server, "GET", &script, &[]);
    assert_eq!(status, 200, "{script}");
    assert!(head.contains("content-type: text/javascript"), "{head}");
    assert!(head.contains("immutable"), "{head}");
    assert!(!body.is_empty());
    let (status, head, _) = http_full(&web.server, "GET", &style, &[]);
    assert_eq!(status, 200, "{style}");
    assert!(head.contains("content-type: text/css"), "{head}");
    assert_eq!(http_full(&web.server, "GET", "/index.html", &[]).0, 200);
    assert_eq!(
        http_full(&web.server, "GET", "/no/such/file.js", &[]).0,
        404
    );

    // A team's server hosts the same files.
    make_token(p, "team", None);
    let team = start_server(p, &[]);
    let (status, _, again) = http_full(&team, "GET", "/", &[]);
    assert_eq!(status, 200);
    assert_eq!(again, page);
}

// verifies: REQ-WEB-0006.S2
#[test]
fn the_files_have_safe_headers_and_take_only_get_and_head() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let web = start_web(p);
    let (status, head, body) = http_full(&web.server, "HEAD", "/", &[]);
    assert_eq!(status, 200);
    assert!(body.is_empty(), "{body}");
    assert!(head.contains("content-length: "), "{head}");
    for wanted in [
        "content-security-policy: default-src 'self'",
        "x-content-type-options: nosniff",
        "referrer-policy: no-referrer",
    ] {
        assert!(head.contains(wanted), "{wanted} in {head}");
    }
    for method in ["POST", "DELETE"] {
        let (status, head, _) = http_full(&web.server, method, "/", &[]);
        assert_eq!(status, 405, "{method}");
        assert!(head.contains("allow: get, head"), "{head}");
    }
    let (status, _, _) = http_full(&web.server, "GET", "/", &[("Host", "evil.example")]);
    assert_eq!(status, 403);
}

fn project_with_a_theme(p: &Path) {
    project_with_two_requirements_and_an_adr(p);
    fs::create_dir_all(p.join("themes/ocean")).unwrap();
    fs::write(
        p.join("themes/ocean/theme.json"),
        "{\"name\": \"Ocean\", \"mode\": \"dark\"}\n",
    )
    .unwrap();
    fs::write(
        p.join("themes/ocean/theme.css"),
        ":root[data-theme=\"ocean\"] { --surface: #012; }\n",
    )
    .unwrap();
    set_web_config(p, "web:\n  themes: themes\n");
}

// verifies: REQ-WEB-0007.S1
#[test]
fn the_themes_of_the_project_are_listed_and_hosted_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme(p);
    fs::create_dir_all(p.join("themes/half")).unwrap();
    let web = start_web(p);
    let list = |web: &WebServer| -> serde_json::Value {
        let (status, _, body) = http_full(&web.server, "GET", "/themes/index.json", &[]);
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).unwrap()
    };
    let first = list(&web);
    assert_eq!(
        first["themes"],
        serde_json::json!([{
            "id": "ocean", "name": "Ocean", "mode": "dark", "css": "themes/ocean/theme.css",
        }])
    );
    assert_eq!(first["problems"][0]["theme"], "half");
    assert!(
        first["problems"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("theme.json")
    );

    let (status, head, css) = http_full(&web.server, "GET", "/themes/ocean/theme.css", &[]);
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/css"), "{head}");
    assert_eq!(
        css,
        fs::read_to_string(p.join("themes/ocean/theme.css")).unwrap()
    );

    // A theme added while the server runs is there on the next request.
    fs::create_dir_all(p.join("themes/paper")).unwrap();
    fs::write(p.join("themes/paper/theme.json"), "{\"mode\": \"light\"}").unwrap();
    fs::write(p.join("themes/paper/theme.css"), ":root {}").unwrap();
    let second = list(&web);
    let names: Vec<&str> = second["themes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ocean", "paper"]);
    assert_eq!(second["themes"][1]["name"], "paper");
}

// verifies: REQ-WEB-0007.S2
#[test]
fn nothing_outside_the_folder_of_themes_is_served() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme(p);
    fs::write(p.join("themes/ocean/notes.sh"), "echo hi\n").unwrap();
    fs::write(p.join("themes/ocean/.hidden.css"), "a {}\n").unwrap();
    fs::write(p.join("secret.css"), "a {}\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(p.join("secret.css"), p.join("themes/ocean/link.css")).unwrap();
    let web = start_web(p);
    for path in [
        "/themes/ocean/../../.oxispec/config.yaml",
        "/themes/ocean/%2e%2e/%2e%2e/secret.css",
        "/themes/%2e%2e/secret.css",
        "/themes/ocean/..%2f..%2fsecret.css",
        "/themes/ocean/.hidden.css",
        "/themes/ocean/notes.sh",
        "/themes/ocean/link.css",
        "/themes/ocean",
        "/themes/nope/theme.css",
    ] {
        assert_eq!(http_full(&web.server, "GET", path, &[]).0, 404, "{path}");
    }
    // With no folder in the config there is no list.
    let bare = tempfile::tempdir().unwrap();
    project_with_two_requirements_and_an_adr(bare.path());
    let web = start_web(bare.path());
    assert_eq!(
        http_full(&web.server, "GET", "/themes/index.json", &[]).0,
        404
    );
}

// verifies: REQ-WEB-0008.S1
#[test]
fn another_front_end_replaces_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme(p);
    fs::create_dir_all(p.join("site")).unwrap();
    fs::write(p.join("site/index.html"), "<html>my own front end</html>").unwrap();
    fs::write(p.join("site/app.js"), "console.log(1);\n").unwrap();
    set_web_config(p, "  app_dir: site\n");
    let web = start_web(p);
    let (status, _, page) = http_full(&web.server, "GET", "/", &[]);
    assert_eq!(status, 200);
    assert_eq!(page, "<html>my own front end</html>");
    let (status, head, js) = http_full(&web.server, "GET", "/app.js", &[]);
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/javascript"), "{head}");
    assert_eq!(js, "console.log(1);\n");
    assert_eq!(http_full(&web.server, "GET", "/assets/x.js", &[]).0, 404);
    // The API and the themes are as before.
    assert_eq!(api_get(&web.server, &web.token, "/api/v1/tree").0, 200);
    assert_eq!(
        http_full(&web.server, "GET", "/themes/ocean/theme.css", &[]).0,
        200
    );
}

// verifies: REQ-WEB-0008.S2
#[test]
fn a_front_end_that_will_not_do_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    fs::create_dir_all(p.join("empty")).unwrap();
    set_web_config(p, "web:\n  app_dir: empty\n");
    let out = run(p, &["web", "--listen", "127.0.0.1:0"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("index.html"), "{}", out.stderr);

    let outside = tempfile::tempdir().unwrap();
    project_with_two_requirements_and_an_adr(outside.path());
    set_web_config(outside.path(), "web:\n  app_dir: ../elsewhere\n");
    let out = run(outside.path(), &["web", "--listen", "127.0.0.1:0"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("app_dir"), "{}", out.stderr);

    // Of a folder that does have a front end, only what is in it is served.
    let good = tempfile::tempdir().unwrap();
    let g = good.path();
    project_with_two_requirements_and_an_adr(g);
    fs::create_dir_all(g.join("site")).unwrap();
    fs::write(g.join("site/index.html"), "<html></html>").unwrap();
    fs::write(g.join("secret.js"), "x\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(g.join("secret.js"), g.join("site/link.js")).unwrap();
    set_web_config(g, "web:\n  app_dir: site\n");
    let web = start_web(g);
    for path in [
        "/../secret.js",
        "/%2e%2e/secret.js",
        "/link.js",
        "/.git/config",
    ] {
        assert_eq!(http_full(&web.server, "GET", path, &[]).0, 404, "{path}");
    }
}

/// Writes a program that stands in for a browser: it leaves a mark and stops.
#[cfg(unix)]
fn fake_browser(dir: &Path, name: &str, mark: &Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    fs::write(
        &path,
        format!("#!/bin/sh\necho ran > '{}'\nexit 1\n", mark.display()),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

// verifies: REQ-EXPORT-0004.S1
#[test]
fn a_pdf_has_a_page_for_the_cover_the_contents_and_each_node() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let file = p.join("out/spec.pdf");
    let out = run(p, &["export", "--format", "pdf", "--out", "out/spec.pdf"]);
    if out.code == 2 && out.stderr.contains("--browser PATH") {
        // A machine with no browser cannot make a PDF; the CI images have one.
        eprintln!("skipped: no browser on this machine");
        return;
    }
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("spec.pdf"), "{}", out.stdout);
    let bytes = fs::read(&file).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    // The pages of the document are the objects `/Type /Page`, as against `/Type /Pages`.
    let text = String::from_utf8_lossy(&bytes);
    let pages = text.matches("/Type /Page").count() - text.matches("/Type /Pages").count();
    assert_eq!(pages, 5, "a cover, the contents and three nodes");
    assert!(!file.with_extension("pdf.part").exists());
    // The project itself has nothing new in it: no token and no audit log.
    assert!(!p.join(".oxispec/server").exists());
}

// verifies: REQ-EXPORT-0004.S2
#[test]
fn a_pdf_refuses_a_choice_it_cannot_print() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let cases: [(&[&str], &str); 5] = [
        (&["export", "--format", "pdf"], "--out"),
        (
            &[
                "export",
                "--format",
                "pdf",
                "--out",
                "a.pdf",
                "REQ-AUTH-0001",
                "REQ-AUTH-0002",
            ],
            "one ID",
        ),
        (
            &[
                "export",
                "--format",
                "pdf",
                "--out",
                "a.pdf",
                "--with-trace",
            ],
            "--with-trace",
        ),
        (
            &[
                "export",
                "--format",
                "pdf",
                "--out",
                "a.pdf",
                "REQ-GONE-0001",
            ],
            "no node with id",
        ),
        (
            &[
                "export", "--format", "pdf", "--out", "a.pdf", "--theme", "nonesuch",
            ],
            "no theme `nonesuch`",
        ),
    ];
    for (args, words) in cases {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stdout);
        assert!(out.stderr.contains(words), "{args:?}: {}", out.stderr);
        assert!(!p.join("a.pdf").exists(), "{args:?}");
    }
    // The options of a PDF are not taken for the JSON export.
    let out = run(p, &["export", "--theme", "dark"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--format pdf"), "{}", out.stderr);
}

// verifies: REQ-EXPORT-0005.S2
#[cfg(unix)]
#[test]
fn the_browser_of_the_flag_runs_and_one_that_does_not_answer_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let marks = tempfile::tempdir().unwrap();
    let (flag_mark, config_mark) = (marks.path().join("flag"), marks.path().join("config"));
    let flag = fake_browser(marks.path(), "from-flag", &flag_mark);
    let configured = fake_browser(marks.path(), "from-config", &config_mark);
    set_web_config(p, &format!("web:\n  browser: {}\n", configured.display()));
    let out = run(
        p,
        &[
            "export",
            "--format",
            "pdf",
            "--out",
            "a.pdf",
            "--browser",
            flag.to_str().unwrap(),
        ],
    );
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("did not answer"), "{}", out.stderr);
    assert!(flag_mark.exists(), "the browser of the flag did not run");
    assert!(
        !config_mark.exists(),
        "the browser of the config ran as well"
    );
    assert!(!p.join("a.pdf").exists());
}

// verifies: REQ-EXPORT-0005.S3
#[cfg(unix)]
#[test]
fn the_browser_of_the_config_is_used_when_none_is_given() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_two_requirements_and_an_adr(p);
    let marks = tempfile::tempdir().unwrap();
    let mark = marks.path().join("config");
    let configured = fake_browser(marks.path(), "from-config", &mark);
    set_web_config(p, &format!("web:\n  browser: {}\n", configured.display()));
    let out = run(p, &["export", "--format", "pdf", "--out", "a.pdf"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(
        mark.exists(),
        "the browser of the config did not run: {}",
        out.stderr
    );
    assert!(!p.join("a.pdf").exists());
}

/// A project whose themes are in `design/themes`.
fn project_with_a_theme_folder(p: &Path) {
    project_with_two_requirements_and_an_adr(p);
    fs::create_dir_all(p.join("design/themes")).unwrap();
    set_web_config(p, "web:\n  themes: design/themes\n");
}

// verifies: REQ-WEB-0022.S1
#[test]
fn a_theme_is_started_from_the_full_list_of_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    let out = run(p, &["web", "theme", "init", "ocean", "--mode", "dark"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let folder = p.join("design/themes/ocean");
    let info: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(folder.join("theme.json")).unwrap()).unwrap();
    assert_eq!(info["name"], "ocean");
    assert_eq!(info["mode"], "dark");
    let css = fs::read_to_string(folder.join("theme.css")).unwrap();
    assert!(css.contains(":root[data-theme=\"ocean\"] {"), "{css}");
    // The semantic tokens are set to the dark theme, each with what it is for.
    assert!(
        css.contains("/* Surface: the page */\n  --surface: var(--palette-gray-900);"),
        "{css}"
    );
    assert!(
        css.contains("--type-risk: var(--palette-amber-300);"),
        "{css}"
    );
    // The basic tokens are there too, as comments with their defaults.
    assert!(css.contains("/* --palette-gray-0: #ffffff; */"), "{css}");
    assert!(css.contains("/* --print-margin: 20mm; */"), "{css}");
    // A theme that is started is a good one.
    let checked = run(p, &["web", "theme", "check", "ocean"]);
    assert_eq!(checked.code, 0, "{}", checked.stdout);
}

// verifies: REQ-WEB-0025.S1
#[test]
fn a_theme_can_be_started_with_a_package_that_previews_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    let out = run(p, &["web", "theme", "init", "ocean", "--package"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("npm run preview"), "{}", out.stderr);
    let folder = p.join("design/themes/ocean");
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(folder.join("package.json")).unwrap()).unwrap();
    assert_eq!(
        manifest["devDependencies"]["@oxispec/design"],
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(manifest["scripts"]["preview"], "oxispec-design preview .");
    assert_eq!(manifest["private"], true);
    assert_eq!(
        fs::read_to_string(folder.join(".gitignore")).unwrap(),
        "node_modules/\n"
    );
    // The extra files do not make it a worse theme.
    let checked = run(p, &["web", "theme", "check", "ocean"]);
    assert_eq!(checked.code, 0, "{}", checked.stdout);
}

// verifies: REQ-WEB-0025.S2
#[test]
fn a_theme_has_no_package_unless_one_is_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    assert_eq!(run(p, &["web", "theme", "init", "ocean"]).code, 0);
    let folder = p.join("design/themes/ocean");
    assert!(folder.join("theme.css").exists());
    assert!(!folder.join("package.json").exists());
    assert!(!folder.join(".gitignore").exists());
}

// verifies: REQ-WEB-0022.S2
#[test]
fn a_theme_is_not_started_from_a_bad_name_or_over_another() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    assert_eq!(run(p, &["web", "theme", "init", "ocean"]).code, 0);
    let before = fs::read_to_string(p.join("design/themes/ocean/theme.css")).unwrap();
    for (args, words) in [
        (
            &["web", "theme", "init", "a/b"][..],
            "not a name for a theme",
        ),
        (
            &["web", "theme", "init", "ocean", "--mode", "dark"],
            "already exists",
        ),
        (
            &["web", "theme", "init", "sea", "--from", "nonesuch"],
            "no shipped theme `nonesuch`",
        ),
    ] {
        let out = run(p, args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains(words), "{args:?}: {}", out.stderr);
    }
    assert!(!p.join("design/themes/sea").exists());
    assert!(!p.join("design/themes/a").exists());
    assert_eq!(
        fs::read_to_string(p.join("design/themes/ocean/theme.css")).unwrap(),
        before
    );
}

// verifies: REQ-WEB-0023.S1
#[test]
fn a_theme_that_was_started_is_a_good_theme() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    for (name, mode) in [("sea", "light"), ("night", "dark")] {
        assert_eq!(
            run(p, &["web", "theme", "init", name, "--mode", mode]).code,
            0
        );
    }
    let out = run(p, &["web", "theme", "check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("2 themes checked: 0 errors, 0 warnings"),
        "{}",
        out.stdout
    );
    let out = run(p, &["web", "theme", "check", "sea", "--json"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["errors"], 0);
    assert_eq!(json["themes"][0]["theme"], "sea");
}

// verifies: REQ-WEB-0023.S2
#[test]
fn a_theme_with_faults_has_errors_that_name_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    assert_eq!(run(p, &["web", "theme", "init", "sea"]).code, 0);
    let folder = p.join("design/themes/sea");
    let css = fs::read_to_string(folder.join("theme.css")).unwrap();
    fs::write(
        folder.join("theme.css"),
        css.replace("--surface:", "--surfce:")
            .replace("data-theme=\"sea\"", "data-theme=\"lake\""),
    )
    .unwrap();
    fs::write(
        folder.join("theme.json"),
        "{\"name\": \"sea\", \"mode\": \"blue\"}",
    )
    .unwrap();
    let out = run(p, &["web", "theme", "check", "sea"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    for words in [
        "`--surfce` is not a token of the design system",
        "`mode` has to be `light` or `dark`",
        "`:root[data-theme=\"sea\"]`",
    ] {
        assert!(out.stdout.contains(words), "{words}: {}", out.stdout);
    }
    let out = run(p, &["web", "theme", "check", "nonesuch"]);
    assert_eq!(out.code, 2);
}

// verifies: REQ-WEB-0023.S3
#[test]
fn a_theme_is_checked_for_colours_that_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    project_with_a_theme_folder(p);
    assert_eq!(run(p, &["web", "theme", "init", "grey"]).code, 0);
    assert_eq!(run(p, &["web", "theme", "init", "odd"]).code, 0);
    let edit = |name: &str, from: &str, to: &str| {
        let file = p.join(format!("design/themes/{name}/theme.css"));
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(from), "{from}");
        fs::write(file, text.replace(from, to)).unwrap();
    };
    edit(
        "grey",
        "--text: var(--palette-gray-900);",
        "--text: #777777;",
    );
    edit(
        "grey",
        "--surface: var(--palette-gray-0);",
        "--surface: #808080;",
    );
    let out = run(p, &["web", "theme", "check", "grey"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("`--text` on `--surface` is 1.1"),
        "{}",
        out.stdout
    );

    edit(
        "odd",
        "--text: var(--palette-gray-900);",
        "--text: rgb(17 24 39);",
    );
    let css = p.join("design/themes/odd/theme.css");
    let text = fs::read_to_string(&css).unwrap();
    let without_accent: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("--accent:"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(css, without_accent).unwrap();
    let out = run(p, &["web", "theme", "check", "odd"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("`--accent` is not set"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("the colour of `--text` (rgb(17 24 39)) cannot be read"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("0 errors, 2 warnings"),
        "{}",
        out.stdout
    );
}
