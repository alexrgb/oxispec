# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com), and the project follows [Semantic Versioning](https://semver.org). See [docs/versioning.md](docs/versioning.md) for the rules. Only release pull requests edit this file.

## [Unreleased]

## [0.3.0] - 2026-12-13

The web app, its design system and export to PDF.

### Added

- **A web app.** `oxispec web` serves an app on this machine, opens it with a token that is kept in memory and written nowhere, and shows the menu of the documents, a page for each document (its text, links, code and tests, and where it sits in its type), a search box on every page, and a page of the structure of the project with the counts and the coverage. The texts of the interface are in English, German, Spanish, French, Japanese, Polish, Russian and Chinese; the app opens in the language of the browser. `oxispec serve` has a read-only JSON API under `/api/v1/` for it (`tree`, `nodes/ID`, `search`, `structure`), and `web: app_dir:` hosts another front end in its place.
- **A design system and themes.** Every colour, size and space of the app is a token, and a check fails on a value in a component. There is a light and a dark theme that follow the system until the reader chooses, and a project adds its own under `web: themes:`. `oxispec web theme init NAME` starts a theme from the full list of tokens, each with what it is for; `oxispec web theme check` reports unknown tokens, a rule that never applies, tokens left out, and colours with too little contrast. `--package` adds a `package.json` so the theme can be looked at in the stories of every component.
- **The package `@oxispec/design`** (same version as oxispec): the tokens, the shipped themes, the React components as source, and `oxispec-design preview`, for a team that writes its own front end or a theme. It is built from `web/` by `npm run build:design`.
- **`oxispec export`** writes the nodes of a project as one JSON document: every type of node, the links between them and the text.
- **`oxispec export --format pdf --out FILE`** prints the print view of the app (a cover, contents, and each document on a page) with a headless Chrome, Chromium or Edge, found in the usual places or named by `--browser` or `web: browser:`. `--theme` names the theme; a choice that selects nothing is refused before the browser starts, and the file is written whole or not at all. The print view is also reached from the app by "Save as PDF".

### Fixed

- Updated `notify` to 8.2.2.

## [0.2.0] - 2026-12-11

### Added

- `read <name> --json` gives each requirement as `blocks`: the statement of every `### Requirement:` and its scenarios, each with its name, anchor and text, so a program does not have to split the markdown. `read --json` is now machine output whose schema is kept stable, like `check --json` and `show --json`.

### Fixed

- `read` no longer leaves out a requirement whose ID has no domain, such as `REQ-0003`. It is listed with its folder, or under `requirements` when it is in none, and `domain` is `null` in `--json` where no ID has one.

## [0.1.0] - 2026-12-10

The first release that is published to crates.io, npm and the Homebrew tap. It holds everything in the release candidates below, and these changes since 0.1.0-rc.14.

### Added

- **Test cases with steps.** `oxispec new test-case` writes a test case that verifies a story, use case, rule or scenario, with `automation` (manual, automated, planned) and `priority`. A passed or failed result passes to what the test case verifies, in `trace`, `coverage --require-pass`, `test-plan` and the release gate on failing tests. `oxispec test-case list` shows each with its state. `check` and `coverage` report a test case that verifies nothing, or whose `automation` does not match the code (W034 to W037). The guide has a page, "Test cases, runs and plans".
- **Runs by hand.** `oxispec test-run start`, `record` and `done` keep the results of a person's testing in `test-runs/`. A result stops counting when the text of the test case, or of what it verifies, changes.
- **Plans.** `oxispec test-plan TP-…` lists the test cases of a plan with their states, and its runs. With an approved plan, `release check` has the gate `test-cases-run` (`test_cases: { gate: warn }` makes it a warning).
- The skill `oxispec-write-test-cases`, and the state of each test case on the static site.
- **Node types of your own,** declared under `types:` in the config, with optional statuses and required fields (W032, W033).

### Changed

- `coverage` fails only on errors, so its new warnings do not fail it.
- `site` is about twice as fast on a large project, and `diff` and `ci` about three times as fast on a project of 100,000 nodes.
- `serde-saphyr` is held at 2.0: later versions refuse a key with no value, such as `nodes:`.

### Fixed

- A test run is readable when the commit hash, the name or the environment looks to YAML like something other than text (`12e4567`, or a value with `: ` in it).
- `import adr` reads bold fields, dates written in words, "supersedes in part", and does not repeat the number in a title.
- A task that names a family of IDs (`TC-CAL`, `REQ-BILLING`) is not reported as naming a node that does not exist (W027).
- An annotation in code finds an ID of one segment, such as `T06`, when `ids:` allows it.
- `init` treats a documents folder that holds only hidden files as empty.
- `new --help` and `formats list` name every node type, not only those with a command or a profile.

## [0.1.0-rc.14] - 2026-12-07

### Added

- **Search by section, in every document.** `oxispec search` finds sections of any markdown file in the project, nodes or not, and returns the best section of each file with its heading trail and a snippet. It finds parts of words and names from code by their parts (`refundPayment` by `refund payment`), and titles from the front matter.
- **Documents in several languages.** `search:` in the config lists the languages of the documents (`document_languages`), the languages people search in (`query_languages`) and which files are in which (`paths`, or `language:` in a file's front matter). A language with a stemmer is matched by stems, Japanese, Chinese and Thai by pairs of characters.
- **Related words.** `oxispec search-words list` shows the sections that have no related words in a language, or old ones, and `search-words add` keeps the translations, synonyms and word forms an agent wrote for them, in `.oxispec/search-words/`. Search finds a section by them at half the weight of its text. The skill `oxispec-write-search-words`.
- **Vectors, if you set them up.** `oxispec index --vectors [--dry-run]` makes vectors of the sections with a command named in your own settings (`~/.config/oxispec/config.yaml`, `embedding:`), never in the project's. A search then adds the sections nearest in meaning, marked `[similar]`, and falls back to words when the command fails; `--no-vectors` leaves them out. The program `oxispec-embed` speaks the protocol for Ollama (`oxispec-embed ollama`) and for OpenAI's API or a service that speaks it (`oxispec-embed openai`, key from `OPENAI_API_KEY`), over http or https. The skill `oxispec-setup-vectors`.
- `oxispec-stress search` measures search: what is found, the time to index and to answer, and the size of the index, from 100 to 50,000 documents.

### Changed

- The search index is made again the first time a search runs after the update.

### Fixed

- `coverage --require-pass` counts a user story, use case, business rule or statement only when its test passed, lists a failing one, and fails the gate `tests-passing` for it.
- `diff` and `ci` read a past revision with the project's `ignore:` and `ids:`, so ignored files and allowed IDs are not shown as removed or fixed.
- A range in a `verifies` or `implements` link (`US-A-0001..0003`) covers each ID in `coverage` and `trace`.
- An `ignore:` entry that names a folder leaves out what is under it, and an entry that is not a glob is an error instead of dropping the whole list.
- `check --changed` reports an unknown link kind (W004) when any node that uses it changed, not only the first one.
- `diff` and `ci` do not report W004 or W031 as new and fixed at once when only the text that quotes other files changed.
- `serde_json` is updated to 1.0.157 for RUSTSEC-2026-0649 and RUSTSEC-2026-0650.
- A key that an `ids:` entry does not have (`nodes:` for `node:`) is an error with the line of the config, not a plain pattern.

## [0.1.0-rc.13] - 2026-12-05

### Fixed

- The warning of `coverage --status` looks at every type `coverage` counts (requirements, user stories, use cases, business rules and statements). In rc.12 it looked at requirements only, so a project with user stories and no requirement was told that no status was in use while its stories were counted.

## [0.1.0-rc.12] - 2026-12-04

### Added

- W031 names a type when the project's other IDs with the same first part (`US-`) all have one, and `check --json` gives the file's ID with it.
- A link written in a node carries the ID of that node: `trace --json` has `node` next to `path` and `line` in `verified_by` and `implemented_by`, and `trace ID` prints it.

### Changed

- `init` makes no empty module folders inside a documents folder that already holds files, and says so; `new` and the imports make the folder they need.

### Fixed

- `coverage --status` ignores case, and warns on stderr with the statuses in use when no requirement has the one asked for.
- A first heading that is only the node's own ID is not read as its title, so `list` and `trace` print the ID once. The local cache is rebuilt once.
- The skill `oxispec-adopt-docs` is corrected after a run that followed it: the `init` command, the order of the steps, and warnings that protect the project's own files.
- The locked version of `pin-project-lite`, which was withdrawn from crates.io, is updated.

## [0.1.0-rc.11] - 2026-11-30

### Added

- **More kinds of document.** The node types `user-story`, `use-case`, `business-rule`, `open-question`, `threat`, `epic` and `statement` (a numbered sentence that needs no scenario, such as a business, non-functional or security requirement) are known, each with a format profile whose sections are all optional. `relates-to` is a link kind for two nodes that are connected and nothing more.
- **Coverage through nodes.** A user story, use case, business rule or statement is covered when a node links to it with `verifies` (a `test-case` node, say). `coverage` counts them on a line of their own and lists those nothing verifies, `--fail-under` takes them into account, and `trace ID` shows the node that verifies or implements it.
- **Documents that are not nodes.** `ignore:` in the config lists markdown files that are not read as nodes (templates, drafts). A file with an `id` and no `type` is the warning W031, not an error; a `type` with no `id` is still E003.
- **IDs of your own shape.** An ID that matches a pattern of `ids:` may be the ID or an alias of a node even with one segment (`T06`, `LLM08`). An entry can be `{ pattern, node: true }`, so a link to an ID of that shape with no node is still E002.
- **The skill `oxispec-adopt-docs`.** An agent turns the documents a team already wrote (stories, test cases, ADRs, rules, questions) into nodes with explicit links, with the person deciding what each kind and column means, and lists what the documents get wrong for their owners.

### Changed

- An unknown link kind is one warning (W004) for the project and kind, with the number of nodes that use it, not one for every node.
- `coverage` prints `n/a` where there is nothing to measure, not 100% (`--json` keeps the number).

## [0.1.0-rc.10] - 2026-11-27

First release. The program is early: the file format, the command line and the JSON outputs may still change before 1.0 (see [docs/versioning.md](docs/versioning.md)), and the library `oxispec-core` has no stability promise yet.

### Added

- **The graph.** Nodes as markdown with YAML front matter, typed links with computed reverse links, scenario IDs, and structural checks (`init`, `modules`, `new`, `link`, `check`, `show`). Modules and presets choose what a project uses. A local index with content hashing, and a text index for `search`.
- **History.** `--at` on `show`, `check` and other commands, `history`, `diff`, `rollback`, `tag`, and `check --changed`.
- **Change and release.** Change sets with a lifecycle and a recorded approval, tasks under `## Tasks` (progress in `show` and `change list`, `change task done` and `undo`, the tasks that name a requirement in `show`, and warnings W027 and W028), and `release prepare`, `check`, `publish` and `list` with generated notes, a suggested SemVer bump and gates.
- **CI.** `oxispec ci` reports only the findings a change introduces, with SARIF, JUnit and pull request comment output. `oxispec site` builds a static site, with a version picker for releases.
- **Trace.** `spec:` and `verifies:` comments in any language, coverage, suspect links bound with tree-sitter for Rust, Go, TypeScript and JavaScript, `confirm`, test result import (JUnit XML, `go test -json`), and a setting for the languages that are scanned.
- **Projects with their own ID shapes.** `trace.test_ids` finds tests by an ID in their title (`it('TC-CAT-001 lists programs')`), and `trace` lists the tests of a node that has no scenarios. `ids:` names IDs of a project's own shape that need no node (a link to one is not dangling, `trace` lists where it is named), `external:` does the same for the keys of another system such as Jira, with a link only when the config gives a URL with `{id}`, and a range such as `TC-CAT-1200..1212` is read in test titles and links as the IDs it stands for. `sources:` reads the rows of a table or the headings with an ID in existing documents as read-only nodes (type, title, links, fields, the line), with a history of their own, `diff` and `--at`, suspect links and a page each in the site; `link`, `set-status` and `rollback` refuse them. W030 warns about a row with no ID. W002 now says the line of a front matter that is not valid YAML, and that a value with a colon needs quotes.
- **Consistency.** Claims and a vocabulary with an exact solver that reports conflicts with the smallest set of claims. State machines with property checks, counterexample paths, Mermaid diagrams and generated tests. An architecture model (C4 and deployment) with Mermaid views and `forbid` rules, in the format of a profile (`c4-person`, `c4-system`, `c4-container`, `c4-component`, `c4-environment`; `new architecture --format`). W029 warns when the requirements of one ID domain are in more than one folder. A PRD, a test plan, a risk and a tech debt item have profiles too (`one-pager`, `ieee-829`, `treatment-plan`, `principal-and-interest`), chosen with `--format` on `new` or in the config; a profile sets the sections only.
- **Entities.** A node type for the things the specs are about, with typed attributes that claims can use. `oxispec entities` shows what depends on one, `ci` says what a change to one touches and whether it can break a reader, the code that represents it is linked with a `spec:` comment and checked for a field for each attribute, and the nodes about an entity are to review when it changes.
- **Records of work.** Tech debt, a risk register, test plans read against the tests, and product requirements documents, each a node type with checks, a command and a release gate where it fits.
- **Names.** A node can list `aliases`, such as the ID it had in another tool; a link, a `spec:` or `verifies:` marker, `show`, `trace` and `search` that use one read as the node itself (E042 reports an alias that is taken). `oxispec list` lists nodes by type, status and domain, `show --text` prints the text of a node, and `oxispec read NAME` prints the whole specification of one functionality (the folder of its requirements or the domain of their IDs): every requirement with its scenarios and the change sets still open for it.
- **Formats and import.** Format profiles, ADR formats (MADR, Nygard, Y-statement) with `adr convert` and `import adr`, requirement styles (EARS, user stories, Gherkin), compliance profiles, and `import specs` from OpenSpec, Spec Kit, Kiro, plain markdown, a PRD and an OpenAPI description, with a plan that can be looked at and changed first (`--only`, `set --where`). A requirement is a node of its own, an OpenSpec or markdown requirement keeps the ID of its source (`CAR-1` gives `REQ-CAR-1` with that alias), and `--status` sets the status the requirements start with. `import plan start --include-archive` makes each archived OpenSpec change a `merged` change set, approved by the archive and dated by its folder. `domains:` in the config chooses the domain of imported IDs, by the name of a spec or by the prefix of a source ID. The hyphens of a spec's name stay in its folder and domain (`account-and-profile` gives `REQ-ACCOUNT-AND-PROFILE-0001`). `oxispec set-status accepted --domain NAME` sets the status of requirements, for example to accept what an import brought in as drafts.
- **Where the documents are.** `docs_dir` in the config is the folder of the documents, and `oxispec init --docs-dir DIR` sets it. A new project uses `oxispec/` (the architecture model is in `oxispec/architecture`); a config without the key still means `specs`. `oxispec move-docs DIR` moves the documents to another folder at any time and sets `docs_dir`: it reports whether the new folder exists and what is in it, shows each folder as `can move` or `CLASH`, names the folders to rename when something clashes, and moves all or nothing. `--dry-run` writes nothing.
- **Documents of a project.** `oxispec onboard` fixes the kinds of documents a project keeps and the format of each (`--docs type[:format],…`, `--yes`, `--show`, or questions on the terminal); they are written to `documents:` and `formats:` in the config, and `new` then needs no question and refuses a kind that is not on the list.
- **Products and platforms.** A folder with its own `.oxispec/config.yaml` below the project is a product: it is left out of the parent graph, checked with its own config, listed by `oxispec products`, and shown in one site with a product picker. A link `product:ID` names a node of another product; it is checked in the other project, `show` and `ci` report the nodes of other products that link into a change, and the site links to them. With `--at`, the link is read against the other project as it was at that revision. From the top project, `list`, `read`, `search` and `show` take `--product PATH` to read one product; `list` and `search` take `--all-products` and name each node of a product `product:ID`; `show` and `read` find a node or a functionality that only one product has.
- **APIs.** Requirements titled as calls are the operations of an API. `docs openapi` writes an OpenAPI skeleton and compares a file or a running service with the requirements, `api show` gives the card of an operation, and `api index` and `api search` find an operation by meaning with a built-in embedder or an embedding service on your machine.
- **Agents.** Skills for Claude Code, Cursor, GitHub Copilot and Gemini CLI, with `agents update`, `check` and `export`. An MCP server (`oxispec mcp`) with tools, resources, prompts and context packs, `oxispec serve` for many clients over HTTP with limited tokens and an audit log, and `oxispec connect` to write the server into each client's config.
- **Documentation.** A user guide, a command reference, a table of check codes and an MCP tools reference written from the program, and runnable examples of the library.
- `oxispec status`, `oxispec token`, and `oxispec-stress` (a development tool for stress and load tests, not published).

### Fixed

- Concurrent searches, `new` and `link` no longer corrupt the index, repeat an ID or lose an edit.
- A byte order mark in a spec file is read, and a closed pipe no longer panics.
- `machine --tests` no longer runs out of memory on a large machine, and large projects check in seconds (see [docs/review.md](docs/review.md)).

### Known limits

- No hosted server, no sign-in (OIDC) and no database: the specs are files in git.
- The embedding service for `api search` must be reached over plain `http://`, and the built-in embedder matches words, not meaning.
- Claims and entities describe numbers, flags and choices, not free text. There is no check of requirements written in natural language.
- Entities and their code are compared by name, not by type.
- Releases are built for macOS (Apple silicon and Intel), Linux (x86_64 and arm64, glibc) and Windows (x86_64). The binaries are not signed.
