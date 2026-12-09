# Test cases, runs and plans

How a team that writes stories, test cases and a test plan sees whether the plan was carried out. The format of each is in [test-cases.md](../test-cases.md) and [test-plans.md](../test-plans.md); this page goes through the work in order.

## 1. Turn on the module

```bash
oxispec modules add tests
```

## 2. Write test cases for a story

```bash
oxispec new test-case "Remove an item from the cart" --verifies US-CART-0003
oxispec new test-case "Remove the last item" --verifies US-CART-0003 --automation automated
```

Each gets preconditions, numbered steps, an expected result and test data. `--automation` says how it is run: `manual` (the default), `automated` (a test in code runs it) or `planned` (such a test is worth writing). A test in code names the test case it runs:

```rust
// verifies: TC-CART-0002
#[test]
fn removing_the_last_item_empties_the_cart() { /* … */ }
```

An agent can propose the set with the skill `oxispec-write-test-cases`: the usual path, what must be refused, the limits. A person sets `status: ready`.

## 3. Plan

```bash
oxispec new test-plan "Checkout 1.2"
oxispec link TP-0001 covers US-CART-0003
```

The test cases of a plan are those that verify what it covers. A person sets the plan `approved`.

## 4. Run them

Tests in code run in CI, and their results are imported:

```bash
oxispec results import junit.xml     # JUnit XML from any runner, or go test -json output
```

A person runs the manual ones and records each result:

```bash
oxispec test-run start --plan TP-0001 --environment staging
oxispec test-run record RUN-2026-12-09-01 TC-CART-0001 passed
oxispec test-run record RUN-2026-12-09-01 TC-CART-0003 blocked --note "no payment sandbox"
oxispec test-run done RUN-2026-12-09-01
```

The run is a file under `oxispec/test-runs/`, reviewed and kept in git. A result stays current until the test case or what it verifies changes; then the test case is `not run` again. Only a person records a run by hand: the MCP server has no tool for it.

## 5. See where it stands

```bash
oxispec test-plan TP-0001                        # its test cases by story, with states and counts
oxispec test-case list --state not-run           # what is left
oxispec trace US-CART-0003                       # the story, with its test cases and their states
oxispec coverage --require-pass                  # stories pass or fail by their test cases
oxispec site --out site                          # a page per test case and run; a plan with its table of states
```

## 6. Release

With the `releases` module, `oxispec release check` has the gate `test-cases-run` when a plan is approved: every test case of an approved plan passed, or is blocked with a note. To only warn:

```yaml
test_cases:
  gate: warn
```
