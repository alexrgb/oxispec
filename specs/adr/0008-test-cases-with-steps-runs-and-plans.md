---
id: ADR-0008
type: adr
status: accepted
date: 2026-12-07
approved_by: alexrgb
approved_on: 2026-12-07
links:
  amends: [ADR-0006]
---
# ADR-0008: Test cases, with steps, runs and plans

## Context

`test-case` is a known node type, and little more. What oxispec does with one today:

- Its `verifies` link covers a scenario, a user story, a use case, a business rule or a statement, and `coverage` and `trace` count it (ADR-0006).
- Rows of a table in existing documents can be test cases (`sources:`), read-only.
- A test in code is tied to it by its ID in the test's name (`trace.test_ids`), and `trace TC-…` lists those tests.
- Compliance tier 3 asks for test cases to be signed off.

What it does not do:

- There is no profile: no place that oxispec knows for preconditions, steps and the expected result, and no `oxispec new test-case`.
- Nothing says whether a test case is run by hand or by a test in code.
- A test case has no result. `coverage --require-pass` counts a story only when a test **in code** that names the story passed. A story verified by a test case is never passing, even when the test that automates the test case passed.
- A test run by hand leaves no record that oxispec reads.
- A test plan reads requirements and risks. It does not list the test cases of what it covers, and cannot say which of them have run (`docs/test-plans.md`).

So a team that writes stories, test cases and a test plan, the usual chain in QA, gets links between them and nothing that says whether the plan was carried out.

## What is asked

- Write test cases in the format QA teams use, by hand or with an agent from a story.
- Know for each test case whether it passed, from a test in code or from a person who ran it.
- See a test plan carried out: its test cases, which ran, which failed, which did not run.
- Block a release on it when the project asks for that.

## Options

### Where the result of a test run by hand is kept

1. **In the test case file**, as fields (`last_result`, `last_run`). One place to look, but each run edits the specification, runs by different people conflict, and a run of fifty test cases touches fifty files.
2. **In the local cache**, like imported results. Nothing to review, but it is lost with the cache, it is not shared, and it is no evidence for a release.
3. **In files of their own in git**, one for each run, read like nodes. They are reviewed and kept with the history, `--at` and `diff` read them, and a run is one file however many test cases it holds.

### Who may record a result of a test run by hand

1. Anyone or anything that can run the command line or the MCP server.
2. A person: the command line records it with their name, and the MCP server has no tool that records a result.

## Decision

Option 3 for where, and option 2 for who.

### 1. A profile for test cases

`test-case` gets a profile, `steps`, with these sections, none required, as for the types of ADR-0006: **Preconditions**, **Steps** (a numbered list), **Expected result**, **Test data**. A step may carry its own expected result (`1. Open the cart. → The cart shows three items.`). Front matter fields:

```yaml
---
id: TC-CART-0001
type: test-case
status: ready              # draft, ready, retired
automation: manual         # manual, automated, planned
priority: high             # optional, free text
links:
  verifies: [US-CART-0003, REQ-CART-0002.S1]
---
```

`oxispec new test-case "Remove an item from the cart" --verifies US-CART-0003` writes one. A row of a table read through `sources:` is a test case too; its columns can fill `automation` and `priority`.

New findings, raised only in a project that has test cases:

- a test case that `verifies` nothing;
- a test case marked `automated` that no test in code names;
- a test case marked `manual` that a test in code names (it may be `automated` now).

### 2. The state of a test case

A test case has one state, computed and never stored:

| State | When |
|---|---|
| `passed` | its latest current result passed |
| `failed` | its latest current result failed |
| `blocked` | a person could not run it and said why |
| `not run` | no result, or only results that are no longer current |

The result comes from where the test case is run:

- **Automated:** the imported results of the tests in code that name it (`oxispec results import`), as for scenarios. All of them have to pass.
- **Manual:** the latest run that holds it (below).

A result is **current** while the test case and the nodes it verifies are unchanged since the result was made. The hash of their text is kept with a run, and a change makes the result old, as a change makes a link suspect. Imported results are current for the commit they were made at, as now.

The state of a test case passes to what it verifies. Under `--require-pass`, a story, a use case, a rule, a statement or a scenario verified by a test case counts as passing when the test case is `passed`. This changes what `coverage --require-pass` prints for projects that have test cases: a story that was listed as verified only by a link is now passing or failing by the state of its test case.

### 3. Runs in git

A run of test cases by hand is a file under `oxispec/test-runs/`, read as a node of the new type `test-run`:

```markdown
---
id: RUN-2026-12-07-01
type: test-run
status: done                 # running, done
run_by: alexrgb
date: 2026-12-07
commit: f2197c4              # what was tested; a version or an environment may be given too
environment: staging
links:
  runs: [TP-0001]            # optional: the plan it carries out
---
# RUN-2026-12-07-01: Checkout before 1.2

| Test case | Result | Note | Hash |
|---|---|---|---|
| TC-CART-0001 | passed | | 3f2a… |
| TC-CART-0002 | failed | total is off by the discount | 9c41… |
| TC-CART-0003 | blocked | staging has no payment sandbox | 77d0… |
```

- `runs` joins the link kinds, from a run to the plan it carries out.
- `oxispec test-run start [--plan TP-0001]` writes the file with the test cases to run and no results.
- `oxispec test-run record RUN-… TC-… passed|failed|blocked [--note …]` fills a row and its hash. `run_by` is the person, from `git config user.name` or `--by`.
- A person may edit the table by hand. `check` reads it: an ID that is not a test case, an unknown result or a run with no `run_by` is an error; a row with no hash is a result that is never current.
- A run is a record. Once `done`, `check` warns when its rows change in a later commit.

### 4. Only a person records a manual result

The MCP server can read runs and states and has no tool that starts or records a run, as it has no tool that approves (ADR-0004). The skill for agents says the same: an agent may write and update test cases, run tests in code and import their results, and never records the result of a test it did not run in code. The command line cannot tell a person from an agent, so this rests on the skill and on review of the run file, as approval does.

### 5. Plans carried out

The test cases of a plan are those that verify what it `covers`, and any test case it `covers` by name. `oxispec test-plan TP-…` lists them with their state, by what they verify, and adds counts: passed, failed, blocked, not run. A run that `runs` a plan is listed with it.

### 6. Reports and gates

- `oxispec test-case list [--state passed|failed|blocked|not-run] [--automation manual|automated|planned] [--plan TP-…]`.
- A release gate `test-cases-run`, present when the project has an approved plan: every test case of an approved plan is `passed`, or `blocked` with a note. It fails the release; `--state` and the config can make it a warning.
- `site` gives each test case and run a page, and a plan its table of states.

### 7. A skill

`oxispec-write-test-cases`: from a story and its acceptance criteria, an agent proposes test cases (positive, negative, boundaries), links each to what it verifies, marks those that a test in code could automate, and leaves `ready` to a person.

## Steps

Each is its own iteration and pull request.

1. The `steps` profile, `automation`, `new test-case`, the findings of point 1.
2. The state of a test case from imported results, and its passing on to what it verifies (`coverage --require-pass`, `trace`).
3. `test-run` nodes, `test-run start` and `record`, current and old results.
4. Plans with their test cases and states, `test-case list`, the gate `test-cases-run`.
5. The skill, the site pages, the guide.

## Consequences

- ADR-0006 is amended: `test-case` is a type with a profile and a state, not only a carrier of `verifies`.
- `coverage --require-pass` reads more: projects with test cases see stories passing or failing that were listed as verified only by a link.
- Runs add files to the repository, one for each run. A team that runs often gets many; they are small, and `ignore:` can leave old ones out of the graph.
- A manual result is only as true as the person who recorded it. oxispec keeps who and against what; it cannot check that the test was done.
- The hash of a row ties a result to the text that was tested, so editing a test case after a run asks for the run again. That is the point, and it will be noticed in a release.
- A test case kept in a table (`sources:`) gets a state and runs, but stays read-only: its steps and fields are edited in the table.
