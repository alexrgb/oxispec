# Trace and coverage

Code and tests tie themselves to the specs with short comments. `oxispec trace` shows the ties, and `oxispec coverage` says which requirements nothing implements and which scenarios no test checks. Both need the `tests` module (`oxispec modules add tests`, included in the `standard` preset).

## Annotations

```rust
/// spec: REQ-AUTH-0012
fn expire_admin_session() {}
```

```go
// verifies: REQ-AUTH-0012.S1
func TestIdleAdmin(t *testing.T) {}
```

```ts
it('ends idle sessions [REQ-AUTH-0012.S1]', () => {})
```

- **`spec: ID`** marks code that implements a requirement. **`verifies: ID`** marks a test. Several IDs can follow, separated by commas: `// spec: REQ-A-0001, REQ-A-0002`. Text after the IDs is ignored. `Spec:` and `Verifies:` work too.
- **A scenario ID in brackets** (`[REQ-AUTH-0012.S1]`) anywhere on a line counts as `verifies`, which suits test names. It must name a scenario, so plain lists such as `[1, 2]` or `[REQ-A-0001]` are not read. It is not read in a Rust file (a Rust test has no title), in a comment, or as an index such as `s["REQ-A-0001.S1"]`.
- A marker only counts **inside a comment**. For Go, Rust, TypeScript and JavaScript the scan uses the same tree-sitter parsers as the suspect links, so a marker counts only when it is the first thing in a real comment: not in a string, a raw string or a string over several lines, and not as an example in the middle of a doc comment (``// spec: REQ-A-0001`` after other words). For other languages there is no parser, and a marker counts after `//`, `#`, `/* */`, `--`, `<!-- -->`, `;`, or docstring quotes, unless that leader stands inside a double-quoted string on its line. IDs must start with capital letters (`REQ`, `ADR`, `CHG`), so prose like `spec: see-above` is left alone.
- A **scenario can only be named if it has an anchor**: `#### Scenario: Idle admin {#S1}`.
- **Links in nodes count as well.** A `test-case` node with `links: {verifies: REQ-AUTH-0012.S1}` covers that scenario, like a comment does.

## What is scanned

Every text file under the project that git does not ignore, except markdown (those are the specs), files over 1 MB, and files that are not UTF-8. Leave more out with globs in `.oxispec/config.yaml`:

```yaml
trace:
  exclude: ["vendor/**", "**/*.generated.*"]
```

### Entities

A `spec:` comment can name an entity (`ENT-0001`) as well as a requirement. The code it is above is then the code that represents the entity, and `oxispec entities` shows it. See [entities.md](entities.md#say-which-code-represents-it).

## Tests named by an ID in their title

A project that already names its tests after a node, as `it('TC-CAT-001 lists programs', ...)`, does not have to add a marker to each one. Give a pattern for those IDs:

```yaml
trace:
  test_ids: ['TC-[A-Z]+-[0-9]+']
```

Every match on a line of a source file counts as `verifies` for the node with that ID, with the same symbol binding as a marker. A match that no node has is left out without a finding, because a pattern can match text that is not one of your IDs. A pattern that is not a valid regular expression stops the scan with the reason. `oxispec trace TC-CAT-001` lists the tests under `verified by` for a node that has no scenarios, such as a `test-case`.

## IDs of your own shape, ranges and other systems

A project's documents may name IDs that are not nodes: test cases kept in a table, or the keys of a task tracker. Say what they look like and oxispec treats a match as a known reference:

```yaml
ids:
  TC: 'TC-[A-Z]+-[0-9]+'          # the whole ID must match
external:
  KAN:
    pattern: 'KAN-[0-9]+'
    url: 'https://example.atlassian.net/browse/{id}'   # optional
```

- A link to such an ID (`verifies: [TC-CAT-1200]`) is not dangling (`E002`), and a test that names it is not an `E014`.
- `oxispec trace TC-CAT-1200` says the ID has no node of its own and lists the tests and code that name it. With `--json` it gives `node: false`, `kind`, `external`, `url` and `mentioned_by`.
- `external` is for another system. An ID is shown as text. A link is built only when `url` is given, with `{id}` in it and `http://` or `https://` at its start. oxispec never fetches the status of an item.
- A range stands for the IDs between its ends: `TC-CAT-1200..1212` or `TC-CAT-1200..TC-CAT-1212`, with leading zeros kept. It works in a test title found by `trace.test_ids` and in a link of a node, and a range that runs backwards, mixes prefixes or has more than 1000 IDs is not read as one.
- An entry of `ids:` can be `{ pattern: 'T[0-9]{2}', node: true }`: an ID of that shape must have a node, so a link to one that has none is `E002` as for any node, and `trace` of it says there is no node. A plain pattern keeps the ID a known reference, which also means that a typo in it is not caught, so use `node: true` for shapes whose items are all nodes.
- An ID that matches a pattern may also be the ID or an alias of a node, even with one segment (`T06`, `LLM08`; the usual form needs two). A link to it then counts as a link to the node, so `show`, `trace` and `coverage` work on it. An ID that matches no pattern keeps the rule: letters and digits in segments separated by hyphens, at least two.
- A pattern that is not a valid regular expression, or a `url` without `{id}`, stops oxispec with the key it is in. So does a key an entry of `ids:` does not have, such as `nodes:` for `node:`.

This does not make a node. For a type, a title, fields and links from the columns of a table, use `sources:`.

## Rows of a table as nodes

A project may keep its test cases or user stories as rows of a table, one file per feature. Say where, and which column is which, and each row is a node, without any change to the documents:

```yaml
sources:
  - files: 'docs/features/*/test-cases.md'    # a glob, relative to the project
    table:
      id: 1                                   # the column of the ID (columns count from 1)
      id_pattern: 'TC-[A-Z]+-[0-9]+'          # optional: the ID inside the cell; without it the whole cell
      type: test-case
      title: 2
      links: { verifies: 3 }                  # the column holds IDs; a range `US-CAT-1..3` is expanded
      fields: { priority: 5, status: 6 }      # `status` and `owner` fill those fields, the rest go to `fields`
```

- A table counts when some row has an ID in the ID column. Other tables of the file, and tables in code blocks, are left alone. A row without an ID in such a table gives `W030` at its line.
- Bold, code ticks and Markdown links in a cell are read as plain text. A cell of links is split at commas, semicolons, slashes and spaces, and words that are not IDs are ignored.
- The node has the file as its `path` and the line of the row as `origin`. `show` prints both, the fields, and the row itself with `--text`. `check` (`E001` for a duplicate, `E002` for a link to nothing), `trace`, `coverage`, `list` and `search` read it like any other node. The type should be one that `check` knows (`test-case`, `requirement`, ...), or W001 says it is not.
- It is read-only. `link`, `set-status`, the debt and risk `status` commands and `rollback` refuse it, naming the file and line, and `rollback --all` leaves it out. Edit the table.
- `history` of a row lists the commits that changed that row, not the other rows of the file. `diff` and `--at` read rows and sections in the documents of a revision, with the `sources:` the project has now.\n- A revision is read with the `ignore:`, `ids:` and `external:` the project has now too, so a change to these settings alone does not show as a change of documents or as a new finding in `diff` and `ci`. `check` applies them to the working tree as usual.
- A link from a test to a row is confirmed and goes suspect like any other: the hash is of what the cells say, so spacing and bold are not a change.
- `site` writes a page for each row (its type, fields and `file:line`) and each section (its own lines).
- Not yet: writing a row (`set-status`, `new`) or rolling one back, which is not planned; a project that wants that keeps its nodes as files (see [ADR-0005](../specs/adr/0005-nodes-that-live-inside-a-document.md)).

### Headings as nodes

A user story that is a heading (`## US-CAT-001: Browse programs`) is a node too:

```yaml
sources:
  - files: 'docs/features/*/spec.md'
    heading: { id_pattern: 'US-[A-Z]+-[0-9]+', type: user-story }
```

A source has `table` or `heading`, not both. A heading outside a code block whose text has a match is a node with that ID and type. The rest of the heading, without separators such as `:` or a dash, is its title. Its place is the lines from the heading to the line before the next heading of the same or a higher level, so its sub-headings belong to it. `show` prints the range, and `show --text` prints those lines. It is read-only like a row, and its hash changes when any line of the section does. A heading gives no links or fields; link to it from a test case table or write the IDs in `links` of other nodes.

## Languages

By default every text file is scanned. To scan only the languages of your project, name them, either at `oxispec init --languages rust,python` or in the config:

```yaml
trace:
  languages: [rust, typescript, python, zig]   # scan only these
  comments:                                    # a language without a grammar
    zig: { extensions: [zig], leaders: ["//"] }
```

`oxispec languages` lists what is known, which languages the project scans, and how each is read. There are two ways to read a language:

| Read with | Languages | What it means |
|---|---|---|
| a grammar | Rust, Go, TypeScript, JavaScript | A tree-sitter parser, built into the binary, finds the comments, and knows the function a comment is about. This is what the suspect links need. |
| comment leaders | Python, Ruby, shell, YAML, TOML, Java, Kotlin, Swift, C#, C, C++, PHP, Scala, Dart, SQL, Lua, Haskell, HTML and XML, Lisp, and any you add | The scan looks for `#`, `//`, `--` and the like before the marker, and skips one inside a double-quoted string. A link has no code side, so only the spec is watched. |

`trace.comments` adds a language by its file extensions and comment leaders, or changes the leaders of a built-in language that has no grammar. It cannot give a language a grammar: that is code, and goes in with a release of oxispec. A name that is not known in `trace.languages`, leaders given for a language with a grammar, or a new language without `extensions` and `leaders` stops the scan with the reason.

The walk uses all cores and nothing is cached. On 50,000 source files (195 MB, 10 cores, macOS), a scan takes about 2 s.

## Commands

```bash
oxispec trace                       # every annotation found
oxispec trace REQ-AUTH-0012         # code and tests for one node, scenario by scenario
oxispec coverage                    # percentages, and what is missing
oxispec coverage --status accepted  # a draft is not expected to be built yet
oxispec coverage --fail-under 80    # exit 1 when a percentage is lower
oxispec coverage --json
```

- **Requirements implemented**: requirements with at least one `spec:` that names them or one of their scenarios.
- **Scenarios verified**: anchored scenarios that a `verifies` names. A `verifies` that names a requirement without a scenario covers all of its scenarios, which is coarser, so prefer the scenario ID.
- **Scenarios without an anchor** cannot be named, so they are counted apart.
- A node of the type `user-story`, `use-case`, `business-rule` or `statement` is covered when a node links to it with `verifies` (a `test-case` node, say); `coverage` counts them on a line of their own, lists those nothing verifies, and `trace` of such a node shows the verifying node. A line with nothing to measure says `n/a`, not 100% (`--json` keeps the number).
- `coverage` exits with 1 on a reference to something that does not exist (below), or under `--fail-under`.

## New check codes

| Code | Meaning |
|---|---|
| E014 | A `spec:` or `verifies:` comment refers to a node that does not exist |
| E015 | A comment refers to a scenario that does not exist |

They are reported by `coverage` with the file and line, not by `oxispec check`, which only reads the specs.

## Suspect links

A `spec:` or `verifies:` comment is a link between a spec and a piece of code. With tree-sitter parsers for **Go, Rust, TypeScript and JavaScript**, OxiSpec knows which function, type or test the comment is about, and hashes it. When a person confirms a link, `.oxispec/trace.lock.json` records the hash of the code and of the spec text. Afterwards the link is **suspect** if either one changed, until someone looks and confirms it again. This is the main way code and specs stay in step.

```bash
oxispec suspect                  # suspect links (exit 1), and what is unconfirmed
oxispec suspect --strict         # unconfirmed links and orphans fail too
oxispec confirm REQ-AUTH-0012    # the links to this node are right, as they are now
oxispec confirm --all            # confirm everything (a good first step when adopting this)
oxispec confirm --all --dry-run
```

- **Which code.** A comment above a function, type or test binds to it. A comment inside a function binds to that function. Above a method in an `impl`, a class or a `describe`, it binds to the method. A scenario ID in a test title binds to the test (`it`, `test`). For a language without a parser the link has no code side, and only the spec is watched.
- **What counts as a change.** The hash covers the code without comments, blank lines or indentation, so reformatting and editing comments do not make a link suspect. Any other change does, including spaces inside a string. The spec side is the hash of the node's whole text after the frontmatter, so editing any scenario of a requirement makes every link to it suspect.
- **States.** `ok`; suspect because the `spec`, the `code` or `both` changed; `unconfirmed` (never confirmed, not a failure unless `--strict`); `orphaned` (confirmed once, but the annotation is gone, for example because its function was renamed; `confirm` drops it).
- **Renames.** A link is identified by its kind, target, file and symbol name, so renaming a function or moving it to another file shows as an orphan plus an unconfirmed link. That is on purpose: a person confirms the new place. Two tests with the same title in one file get `#2`, `#3`.
- **Confirming is a statement by a person** that the code still satisfies the spec. It is recorded in a file under git, so it is reviewed like code. An agent should list suspect links and leave confirming to a person.
- **`oxispec ci`** reports every suspect link as error E016 (with the file and line), so a pull request that changes code or a spec without confirming fails. A project that never confirmed anything has no suspect links, so adopting this does not fail anything by itself.

| Code | Meaning |
|---|---|
| E016 | A link between a spec and code is suspect: either one changed since it was confirmed |

## Test results

Coverage says a test *names* a scenario. Test results say it *passed*. Import what your test runner wrote, then ask:

```bash
cargo nextest run --profile ci        # or: go test -json ./... > go.json, vitest --reporter=junit, pytest --junitxml=...
oxispec results import target/nextest/ci/junit.xml go.json
oxispec coverage --require-pass       # only passing scenarios count, a failing one fails the run
oxispec results show
```

- **Formats.** JUnit XML (nextest, Vitest, Jest with a JUnit reporter, pytest, Maven, `go-junit-report`) and the JSON lines of `go test -json`. The format is detected from the file.
- **Matching a result to a scenario.** Two ways, and both count. A test whose own name contains the scenario ID in brackets (`ends idle sessions [REQ-AUTH-0012.S1]`) names it directly. Otherwise a result belongs to a `verifies:` test when its name matches the test's symbol: `idle` matches `auth::idle`, `crate::auth::tests::idle`, `pkg.idle`, `Class.idle`, and `TestIdle` matches `TestIdle/sub`; for `it('ends idle sessions')` the title must appear in the result's name.
- **A scenario is passing** when at least one result matches and none failed, **failing** when any matching test failed, **skipped** when every match was skipped, and has **no result** when a test names it but no result matches (usually a naming mismatch).
- **Stories, use cases, rules and statements** have no scenarios: a test names the node itself (`verifies: US-CAT-0001`, or the ID in brackets in the test's name), and `--require-pass` counts the node only when such a test passed. A link from another node is not a result. A test case is the exception: it has a state from the tests in code that name it, and passes it on to what it verifies, so a story verified by a passed test case is passing ([test-cases.md](test-cases.md)). A node verified only by other links is not passing; `coverage --require-pass` lists those.\n- **Results are kept in `.oxispec/cache/results.json`**, which git ignores, with the commit that was checked out. They belong to one run, so import them in the same CI job that ran the tests. Several imports add up (a later one replaces a test of the same name, and `--replace` starts over). `coverage` notes when the results are from a different commit than `HEAD`.
- With `--fail-under`, the percentage that counts is the passing one when `--require-pass` is on.

## Release gates

For a project that uses trace annotations (any `spec:` or `verifies:` comment, a lock file, or imported results), `oxispec release check` and `publish` add these gates (see [releases](format.md#releases)):

| Gate | Blocks | Passes when |
|---|---|---|
| `no-suspect-links` | yes | no link between a spec and code changed since it was confirmed |
| `tests-passing` | yes | no scenario, story, use case, rule or statement has a failing test. Only a warning when no results were imported |
| `results-current` | no, warns | the imported results are from this commit |

`check` reads the working tree. `publish` reads the **committed** code, the lock file at `HEAD` and the imported results, so what is tagged is what was checked, and uncommitted edits do not matter. Reading every file of a revision from git is slower than walking the working tree: with 50,000 source files (195 MB), `release check` took about 2 s and `publish` about 16 s. Spec and code live in one repository, so the tag `specs-v<version>` already pins the code commit. Pinning package versions in other repositories comes with workspaces.

## Not built yet

Scenario-level hashes for the spec side, coverage thresholds as a release gate, a cache of scan results for very large repositories, commit trailers (`Spec: CHG-0099`), package detection for Go, Rust and Node, and symbols for Python and other languages.
