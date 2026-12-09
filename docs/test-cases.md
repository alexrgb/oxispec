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
| `not run` | no test names it, no result was imported for one that does, or every result was skipped |

The results come from `oxispec results import` ([trace.md](trace.md)), as for scenarios. `oxispec trace TC-CART-0001` prints `state: passed`, and `trace` of what it verifies lists the test case with its state.

The state passes on to what the test case verifies. Under `coverage --require-pass`, a story, a use case, a rule, a statement or a scenario verified by a test case is passing when the test case is `passed` and failing when it is `failed`, as if the test in code named it directly. So a story that was listed as verified only by a link is now passing or failing by its test case. A test case that verifies a requirement as a whole passes its state to each scenario of it. The same states reach the release gate on failing tests and `oxispec test-plan`.

## Checks

| Code | Where | Meaning |
|---|---|---|
| W034 | `check` | A test case verifies nothing. |
| W037 | `check` | `automation` is not manual, automated or planned. |
| W035 | `coverage` | A test case is marked `automated`, but no test in code names it. |
| W036 | `coverage` | A test case is marked `manual`, but a test in code names it; it may be `automated` now. |

A retired test case gets none of them. W035 and W036 come from `coverage` because only it reads the code; they are warnings and do not make it fail.

## What is not built yet

The steps of ADR-0008 after the second: the state `blocked`, a result for a test case run by hand, which is still `not run`, runs by hand in `oxispec/test-runs/`, plans with their test cases, `test-case list`, the release gate `test-cases-run`, the skill and the site pages.
