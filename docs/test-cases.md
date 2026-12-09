# Test cases

A test case is a node of type `test-case`: what to set up, the steps to take and what should happen, linked with `verifies` to what it checks (a user story, a use case, a business rule, a statement or a scenario of a requirement). It needs the `tests` module. ADR-0008 describes the whole design; what is built so far is below.

## Writing one

```sh
oxispec new test-case "Remove an item from the cart" --verifies US-CART-0003 --priority high
```

writes `oxispec/test-cases/cart-0001-remove-an-item-from-the-cart.md`:

```markdown
---
id: TC-CART-0001
type: test-case
status: draft              # draft, ready, retired
automation: manual         # manual, automated, planned
priority: high             # optional, free text
links:
  verifies: [US-CART-0003]
---
# TC-CART-0001: Remove an item from the cart

## Preconditions

## Steps

1. Open the cart. → The cart shows three items.

## Expected result

## Test data
```

- `--verifies` may repeat. Each target must exist (a node, a scenario such as `REQ-CART-0002.S1`, or an ID of a shape under `ids:`).
- The ID takes the domain of the first `--verifies` target (`US-CART-0003` gives `TC-CART-…`); `--domain` sets another, and with neither the ID is `TC-0001`.
- `--automation` is `manual` (the default), `automated` (a test in code runs it) or `planned` (a test in code is to be written).
- A step may carry its own expected result after `→`.

The sections come from the profile `steps` (`oxispec formats show steps`), none required. Choose it for every test case with `formats: { test-case: steps }` in the config; then `check` also holds the status to draft, ready or retired (E030).

A test case kept as a row of a table (`sources:`, see [trace.md](trace.md)) gets `automation` and `priority` from columns: `fields: { automation: 4, priority: 5 }`.

## A test in code that runs it

A test in code names the test case it automates, as it names a scenario: `// verifies: TC-CART-0001` above the test, or the ID in the test's title with `trace.test_ids` ([trace.md](trace.md)). `oxispec trace TC-CART-0001` lists those tests.

## The state of a test case

A test case has one state, computed and never written down:

| State | When |
|---|---|
| `passed` | every imported result of the tests in code that name it passed |
| `failed` | one of them failed |
| `blocked` | a person could not run it and said why, in a run by hand |
| `not run` | no current result: no test names it, no result was imported for one that does, every result was skipped, or the result in a run is old |

A test case marked `automated` takes its result from the tests in code, imported with `oxispec results import` ([trace.md](trace.md)), as scenarios do. Any other test case takes it from its latest current result in a run by hand (below), and else from the tests in code. `oxispec trace TC-CART-0001` prints `state: passed`, and `trace` of what it verifies lists the test case with its state.

The state passes on to what the test case verifies. Under `coverage --require-pass`, a story, a use case, a rule, a statement or a scenario verified by a test case is passing when the test case is `passed` and failing when it is `failed`, as if the test in code named it directly. So a story that was listed as verified only by a link is now passing or failing by its test case. A test case that verifies a requirement as a whole passes its state to each scenario of it. The same states reach the release gate on failing tests and `oxispec test-plan`.

## Runs by hand

A run of test cases by hand is a file under `oxispec/test-runs/`, of type `test-run`, kept in git with the history:

```sh
oxispec test-run start --plan TP-0001 --environment staging
# created RUN-2026-12-09-01 (oxispec/test-runs/run-2026-12-09-01.md)
oxispec test-run record RUN-2026-12-09-01 TC-CART-0001 passed
oxispec test-run record RUN-2026-12-09-01 TC-CART-0002 blocked --note "staging has no payment sandbox"
oxispec test-run done RUN-2026-12-09-01
```

```markdown
---
id: RUN-2026-12-09-01
type: test-run
status: running              # running, done
run_by: Ana                  # --by, else git user.name
date: 2026-12-09
commit: 3ed9481              # what was tested
environment: staging
links:
  runs: [TP-0001]            # the plan it carries out
---
# RUN-2026-12-09-01: Run of TP-0001

| Test case | Result | Note | Hash |
|---|---|---|---|
| TC-CART-0001 | passed | | 8537c5dc5ca6 |
| TC-CART-0002 | blocked | staging has no payment sandbox | ca9227a8e48e |
```

- `start` lists the test cases to run: with `--plan`, those that verify what the plan `covers` and those it covers by name; without, every test case. Those marked `automated` or `retired` are left out.
- `record` fills the row of a test case, or adds one: the result (`passed`, `failed`, `blocked`; `blocked` needs `--note`), the note and the hash.
- The hash is of the text of the test case and of each node it verifies. A result is current while they are unchanged; once one of them changes, the result is old and the test case is `not run` again, and `trace` says which run holds the old result. Editing a test case after a run asks for the run again. A row with no hash is never current.
- A person may edit the table by hand. `check` reports a run with no `run_by` (E043), a status other than running or done (E044), a row that names something that is not a test case (E045) and a result it does not know (E046).
- `done` closes the run: `record` refuses it from then on, and `diff` and `ci` warn (W038) when the rows of a run that was done change in a later commit. Start a new run instead.

Only a person records a result of a test run by hand. The MCP server has no tool that starts or records a run. An agent writes test cases, runs tests in code and imports their results, and never records the result of a test it did not run in code. The command line cannot tell a person from an agent, so this rests on the skill and on review of the run file, as approval does.

## Listing them

```bash
oxispec test-case list
oxispec test-case list --state not-run --automation manual
oxispec test-case list --plan TP-0001 --json
```

Each test case with its state, how it is run and what it verifies. `--state` is `passed`, `failed`, `blocked` or `not-run`; `--automation` is `manual`, `automated` or `planned`; `--plan` keeps the test cases of a plan. A plan's own report and the release gate `test-cases-run` are in [test-plans.md](test-plans.md).

## Checks

| Code | Where | Meaning |
|---|---|---|
| W034 | `check` | A test case verifies nothing. |
| W037 | `check` | `automation` is not manual, automated or planned. |
| W035 | `coverage` | A test case is marked `automated`, but no test in code names it. |
| W036 | `coverage` | A test case is marked `manual`, but a test in code names it; it may be `automated` now. |

A retired test case gets none of them. W035 and W036 come from `coverage` because only it reads the code; they are warnings and do not make it fail.

## On the site and with agents

`oxispec site` gives each test case and run a page; a test case's page shows its state, and a plan's page a table of its test cases by what they verify, with their states and counts. A site built from the working tree reads the tests in code and the imported results; one built from a revision (`--at`, `--releases` for the tags) reads the runs only. The skill `oxispec-write-test-cases` proposes and writes test cases with the person ([agents.md](agents.md)). A walk through all of it is in the [guide](guide/test-cases.md).
