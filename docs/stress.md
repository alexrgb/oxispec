# Stress and load tests

`oxispec-stress` is a development tool in this repository (`crates/oxispec-stress`, not published and not part of releases). It makes large synthetic projects, times every command on them, and load-tests the MCP server and concurrent command line use. It tests the `oxispec` program that sits next to it, or the one given with `--bin`.

```bash
cargo build --release -p oxispec -p oxispec-stress
./target/release/oxispec-stress run --preset medium          # time every command, check budgets
./target/release/oxispec-stress load --preset medium         # 8 MCP clients at once
./target/release/oxispec-stress load --preset small --mode cli --clients 8 --writers 4
./target/release/oxispec-stress generate --out /tmp/big --preset large   # keep a project to look at
```

## The projects

`generate` writes a project with requirements and scenarios, links, ADRs, a vocabulary with claims, state machines, an architecture model with an environment, annotated code, and git history with tags `v0` and `v1`. Without `--dir`, `run` and `load` make a project in a temporary folder.

| Preset | Requirements | ADRs | State machines (states) | Containers | Commits |
|---|---|---|---|---|---|
| `tiny` | 30 | 5 | 2 (10) | 8 | 5 |
| `small` | 200 | 20 | 5 (20) | 30 | 50 |
| `medium` | 2,000 | 200 | 20 (50) | 300 | 300 |
| `large` | 10,000 | 1,000 | 50 (100) | 1,500 | 1,000 |

Knobs change one thing at a time: `--requirements`, `--commits`, `--machines`, `--machine-states`, `--containers`, and the pathological ones:

| Knob | What it stresses |
|---|---|
| `--hot-claims N` | N claims on one variable, which is the solver's worst case |
| `--machine-states N` | one very large state machine |
| `--fat-kb N` | N kilobytes of text in every requirement |
| `--chain N` | a chain of N requirements that each refine the last |
| `--conflicts N` | N planted pairs of contradicting claims |

The generator is seeded (`--seed`), so a project is the same every time.

## `run`: every command, timed

Each command runs `--repeat` times (default 3). The median wall time and the peak memory of the process are reported (memory is not measured on Windows). The commands: `check` cold and warm, `check --changed`, `index`, `search`, `trace`, `coverage`, `claims`, `machine`, `architecture` views, `context`, `history`, `diff`, `ci` and `site`.

When it makes the project itself, `run` first checks the answers: `check` must report exactly the planted conflicts and no other error or warning. A fast wrong answer is a failure.

A command over its budget (seconds and megabytes, per preset, in `crates/oxispec-stress/src/run.rs`) fails the run. The budget is compared with the best of the runs, because a busy machine makes a run slower and never faster. The budgets are about four times what a laptop measured, so a slow runner passes and a change that makes something several times slower does not. `--no-budget` reports without failing. `--json FILE` writes the numbers.

### How it grows: 10,000, 50,000 and 100,000 requirements

The `large` preset, and the same with `--requirements 45000 --adrs 4500` and `--requirements 90000 --adrs 9000` (about 51,000 and 101,000 nodes). Median of three runs on an Apple M1 Pro with 16 GB, macOS, release build, in seconds:

| Command | 10,000 | 50,000 | 100,000 |
|---|---|---|---|
| `check`, no cache | 0.4 | 1.7 | 5.1 |
| `check`, cached | 0.3 | 1.3 | 2.4 |
| `index` | 0.3 | 1.1 | 3.7 |
| `search`, index built | 0.2 | 1.1 | 1.8 |
| `search`, first time, building the index | 0.9 | 3.7 | 21 |
| `trace` | 0.2 | 0.9 | 2.0 |
| `coverage` | 0.3 | 1.3 | 2.0 |
| `claims` | 0.2 | 1.0 | 2.0 |
| `context` | 0.2 | 0.9 | 1.8 |
| `history` | 0.3 | 1.4 | 1.7 |
| `diff` | 0.8 | 2.6 | 5.5 |
| `ci` | 1.1 | 3.4 | 6.9 |
| `site` | 4.3 | 23 | 45 |
| Peak memory, up to | 235 MB | 920 MB | 1.4 GB |

- Time and memory grow about with the number of files.
- `site` has since read and written its files on several threads, which about halves it: 2.7 s to 1.3 s at 10,000, 12 s to 5 s at 50,000, old and new run one after the other on the same projects. The table has the times from before.
- The exception is reading every file at 100,000: building the search index takes six times as long as at 50,000. This is the file cache of macOS, which does not hold that many files: a script that only reads them all took 1.3 s at 50,000 and 15 to 19 s at 100,000.
- `diff` and `ci` read the old revision from git, and are several times slower when its objects are loose. `git gc` packs them. `generate` does it.

## `search`: facts in several languages among many documents

```bash
./target/release/oxispec-stress search                                  # 100, 1,000 and 10,000 documents
./target/release/oxispec-stress search --sizes 100,50000 --json search.json
./target/release/oxispec-stress search --baseline crates/oxispec-stress/baselines/search.json
./target/release/oxispec-stress search --vectors                          # also make vectors with a stand-in that has no model, and time a search with them
./target/release/oxispec-stress search --model bge-m3                     # make them with a model of Ollama, and print what is found with it
./target/release/oxispec-stress search --model bge-m3 --no-related-words  # without the words an agent writes
```

It writes a project of the given number of documents, three facts in each of eight languages (English, German, French, Spanish, Russian, Polish, Japanese, Chinese) among generated documents, and asks 145 queries: the words of the text, other forms of them, a word inside running text, a question as a sentence, a synonym, a typo, an English query for a text in another language, an ID, the title in front matter, a name from code (`refundPayment`), a fact deep in a long document, a document that is not a node, and a German sentence inside an English document. Some generated documents repeat the words of a query, so that the answer does not always rank first.

The test writes related words, as an agent would, for the documents that hold the facts (not for the generated filler). For each size it prints, for every kind of query and language, how many were found in the first five results (the first twenty for an English query for a fact written in eight languages) and, in brackets, how many in first place, and then the time of the first search, of a search with nothing changed, after editing 1% of the documents, the 95th percentile of a query, the size of the index and the peak memory.

`--baseline` takes a file written by `--json` and fails when a kind of query in a language finds less, or ranks first less often, than the file says. The file in the repository, `crates/oxispec-stress/baselines/search.json`, is what search did when the test was written, so a change to search may find more and never less; when it finds more, write the file again. With 10,000 documents the run also fails when a search with nothing changed, or a query at the 95th percentile, takes a second or more (`--no-budget` turns that off). The reason for the test is [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md); the results are in [search.md](search.md#languages-and-kinds-of-query).

`--model` is run by hand, not in CI: it needs Ollama with the model, and `oxispec-embed` next to the tested binary. What it found with one model is in [search.md](search.md#what-a-real-model-finds).

## `load`: many at once

- **`--mode mcp`** starts `--clients` MCP servers and sends each `--requests` calls, one after another, in the mix an agent makes: searches, reads of one node, context packs, neighbours, and now and then a whole-project check. It reports calls, errors and p50, p95, p99 and max latency per tool, and requests per second. `--max-p95-ms` and `--max-errors` set the pass line.
- **`--mode http`** starts one `oxispec serve` on a free local port, with a token made for the run, and connects `--clients` clients to it, each with one connection kept open. It sends the same mix as `mcp` and reports the same figures. Compare the two on one project to see what sharing one server process costs and saves.
- **`--repeat N`** runs the load N times and prints the median of p50, p95, p99 and requests per second. Runs differ a lot, so compare medians; the figures to compare against are in [benchmarks.md](benchmarks.md).
- **`--mode cli`** runs `--clients` processes that each run `check`, `search`, `trace`, `coverage` and `claims` in turn on one project, so they share its cache and search index. With `--writers N`, that many processes add requirements at the same time, and afterwards no two may share an ID.

## What it found

The first runs found, and the tests now cover:

- Several `oxispec search` processes starting at the same time on a cold cache corrupted the search index (lock errors, missing files). A file lock now serializes building it.
- `oxispec new` processes at the same time picked the same ID, and `oxispec link` processes at the same time on one file lost links. One project lock now covers every command that writes.

## In CI

The `stress` workflow runs every Monday and on request (Actions, `stress`, choose a size). It builds in release mode, runs `run` against the budgets, an MCP load, an HTTP load on one shared server, a command line load with writers, and the pathological shapes. Results are uploaded as JSON.

Tests of the tool itself run with `cargo test`: a `tiny` run with the oracle, a short MCP load, and a command line load with writers.

## Limits to know

- A state machine block is read with a YAML parser budget of about 250,000 nodes, which is roughly 30,000 transitions in one block. Beyond that the block is reported as unreadable (E020).
- A cold start reads files on up to 8 threads. On the `large` preset a cold `check` takes under a second on a CI runner and a few seconds on a slow disk, and a warm one well under a second.
- Each `mcp` client is a process with its own copy of the graph. Many clients on a large project are slow on a small runner for that reason; `--mode http` shares one process instead.
