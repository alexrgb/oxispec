---
name: oxispec-write-test-cases
description: "Propose and write test cases for a story, a use case, a rule or a scenario: positive, negative and boundary cases with steps and expected results, linked to what they verify, each marked manual, automated or planned. Use when asked for test cases, QA scenarios, or how to test a story."
metadata:
  generated-by: oxispec
  content-hash: "0bb9776e4f59a84f"
---

# Write test cases

A test case says how to check one thing a story, a use case, a rule or a scenario promises: preconditions, numbered steps, the expected result, test data. It is a node (`test-case`) that `verifies` what it checks. You propose test cases with the person; a person decides they are ready, and only a person records the result of a run by hand.

## Steps

1. Look first: `oxispec test-case list --plan TP-…` or `oxispec trace US-…` shows the test cases that already verify it. Extend one instead of writing another that checks the same thing.
2. Read what is to be verified: the story and its acceptance criteria, the rule, the scenario. Each criterion is a candidate test case.
3. Propose a set to the person before writing: for each criterion, the usual path (positive), what must be refused or must fail (negative), and the limits (boundaries: empty, one, the most allowed, one more). Say which you would leave out and why.
4. Write each: `oxispec new test-case "Remove the last item from the cart" --verifies US-CART-0003`. Add `--priority` as the project says it. Fill in Preconditions, Steps (one action per step; a step may carry its own result as `→ …`), Expected result (what a person can see, not "works") and Test data.
5. Say how it is run with `--automation`:
   - `automated` when a test in code runs it. Name the test case in that test: `// verifies: TC-CART-0001` above it, or its ID in the test's title when the project sets `trace.test_ids`.
   - `planned` when such a test is worth writing and does not exist yet.
   - `manual` (the default) when a person runs it.
6. Check: `oxispec check` warns about a test case that verifies nothing (W034) an `automated` one that no test in code names (W035) and a `manual` one that a test in code names (W036). `oxispec test-case list` shows the state of each.
7. Keep the status `draft`. A person sets `ready`.

## Running them

- An agent runs tests in code and imports their results (`oxispec results import`). That gives `automated` test cases their state.
- A run by hand (`oxispec test-run start`, `record`, `done`) is for a person. Never record a result of a test you did not run in code, and never edit the table of a run. You may start a run's file when the person asks, and leave the results to them.
- `oxispec test-plan TP-…` shows a plan with its test cases and their states, and `oxispec release check` has the gate `test-cases-run` when a plan is approved.

## Rules

- One test case checks one thing. Split a test case whose expected result has "and" in it.
- A test case is not a test. Linking it to a story does not make the story pass; its state does, from a test in code or a run by hand.
- Do not invent test data, environments or accounts the project does not have. Ask.
