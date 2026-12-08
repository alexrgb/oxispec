//! The stress tool works: it makes a project, `check` agrees with the plan, every command
//! runs, and the load modes finish without a failed request.

use std::process::Command;
use std::sync::OnceLock;

/// Builds the program under test once for all the tests of this file. Each test used to build it
/// itself: the tests run at the same time, and when cargo had to build again (the features of
/// `-p oxispec` differ from those of the whole workspace) it replaced the binary while another
/// test was running it, which failed with "No such file or directory".
fn built() {
    static BUILT: OnceLock<bool> = OnceLock::new();
    let ok = BUILT.get_or_init(|| {
        Command::new(env!("CARGO"))
            .args(["build", "-q", "-p", "oxispec"])
            .status()
            .expect("cargo runs")
            .success()
    });
    assert!(ok, "cargo build -p oxispec failed");
}

fn stress(args: &[&str]) -> std::process::Output {
    // The program under test is built by cargo for the CLI package, not for this one.
    built();
    Command::new(env!("CARGO_BIN_EXE_oxispec-stress"))
        .args(args)
        .output()
        .expect("the stress tool runs")
}

fn ok(args: &[&str]) -> String {
    let out = stress(args);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{args:?}:\n{text}");
    text
}

#[test]
fn a_run_times_every_command_and_the_oracle_agrees_with_planted_conflicts() {
    let text = ok(&[
        "run",
        "--preset",
        "tiny",
        "--conflicts",
        "3",
        "--repeat",
        "1",
        "--no-budget",
    ]);
    assert!(
        text.contains("oracle: check reports exactly the 3 planted conflicts"),
        "{text}"
    );
    for name in [
        "check (cold)",
        "search",
        "ci --base v1",
        "site",
        "machine tests",
    ] {
        assert!(text.contains(name), "{name} is not in:\n{text}");
    }
    assert!(!text.contains("FAILED"), "{text}");
}

#[test]
fn the_mcp_load_finishes_without_failed_requests() {
    let text = ok(&[
        "load",
        "--preset",
        "tiny",
        "--mode",
        "mcp",
        "--clients",
        "3",
        "--requests",
        "15",
    ]);
    assert!(text.contains("requests per second"), "{text}");
}

#[test]
fn the_http_load_finishes_without_failed_requests() {
    let text = ok(&[
        "load",
        "--preset",
        "tiny",
        "--mode",
        "http",
        "--clients",
        "4",
        "--requests",
        "15",
    ]);
    assert!(text.contains("60 requests in"), "{text}");
}

#[test]
fn processes_sharing_a_project_do_not_clash_and_writers_get_distinct_ids() {
    let text = ok(&[
        "load",
        "--preset",
        "tiny",
        "--mode",
        "cli",
        "--clients",
        "4",
        "--requests",
        "6",
        "--writers",
        "3",
    ]);
    assert!(text.contains("0 requirements share an ID"), "{text}");
}

#[test]
fn the_search_test_asks_every_kind_of_query_and_agrees_with_the_baseline() {
    let baseline = format!(
        "{}/baselines/search.json",
        env!("CARGO_MANIFEST_DIR").replace('\\', "/")
    );
    let text = ok(&["search", "--sizes", "100", "--baseline", &baseline]);
    assert!(text.contains("100 documents, 145 queries"), "{text}");
    for kind in ["exact", "typo", "non-node", "code-name", "english-query"] {
        assert!(text.contains(kind), "{kind} is not in:\n{text}");
    }
}

#[test]
fn a_search_that_finds_less_than_the_baseline_fails() {
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("baseline.json");
    std::fs::write(
        &file,
        r#"{"sizes":{"100":{"cells":{"exact/en":{"of":3,"found":9,"first":9}}}}}"#,
    )
    .expect("writes");
    let out = stress(&[
        "search",
        "--sizes",
        "100",
        "--baseline",
        file.to_str().unwrap(),
    ]);
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("exact/en: found 3 of 3, was 9"), "{text}");
}
