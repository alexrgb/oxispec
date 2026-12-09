# Test plans

A test plan says what is tested, how and where, and when testing is done. It is a node of type `test-plan` in `oxispec/test-plans/`, written with `oxispec new test-plan "Checkout release 1.2"`. It needs the `tests` module.

The plan is text for people (scope, approach, levels, environments, exit criteria) plus links that a program can read:

```markdown
---
id: TP-0001
type: test-plan
status: approved
owner: qa-team
date: 2026-11-06
links:
  covers: [REQ-PAY-0001, REQ-PAY-0002, RISK-0003]
---
# TP-0001: Checkout release 1.2
```

| Field | Meaning |
|---|---|
| `status` | `draft`, `approved` or `retired`. A person sets `approved`. |
| `covers` (link) | The requirements and risks in scope. |

A plan uses `covers` and not `verifies` on purpose. Only a test with `// verifies: REQ-PAY-0001.S1` verifies a scenario. A plan that linked to a requirement would otherwise make it look tested.

## Reading a plan against the tests

```bash
oxispec test-plan              # every plan
oxispec test-plan TP-0001      # one
oxispec test-plan --strict     # exit 1 when an approved plan has a gap
oxispec test-plan --json
```

For each requirement it covers, the report gives the number of scenarios, the ones no test names, and the ones whose imported results fail (`oxispec results import`). For each risk it covers, it says whether what mitigates it (`mitigated-by`) is tested: every scenario of those requirements is verified. A risk with nothing that mitigates it is reported as such. Anything else a plan covers (a decision, say) is listed and not read.

The test cases of a plan are those that verify what it covers, and any test case it covers by name; retired ones are left out. The report lists them by what they verify, each with its state, and counts them: passed, failed, blocked, not run ([test-cases.md](test-cases.md)). It lists the runs that carry out the plan (`runs: [TP-0001]`) with their date and status.

```text
TP-0001 Checkout (approved)
  test cases: 1 passed, 0 failed, 1 blocked, 1 not run
    US-CART-0003
      TC-CART-0001  Remove an item  passed
      TC-CART-0002  In code  not run  (automated)
      TC-CART-0003  Pay with a card  blocked
  runs:
    RUN-2026-12-09-01  2026-12-09  done
```

## A release gate

With the `releases` module, `oxispec release check` has the gate `test-cases-run` when the project has an approved plan: every test case of an approved plan is `passed`, or `blocked` with a note saying why. Any other fails the release. To only warn, set it in `.oxispec/config.yaml`:

```yaml
test_cases:
  gate: warn     # block (the default) or warn
```

## Checks

| Code | Meaning |
|---|---|
| E040 | The status is missing or not valid, or `date` is not a date as `YYYY-MM-DD`. |
| W020 | A plan covers nothing. |
| W021 | A requirement is `accepted` and no approved plan covers it. |
| W022 | A live risk at the high or critical level is covered by no approved plan. |

W021 and W022 appear only in a project that has an approved plan, so a project that does not use plans sees neither.

## With an AI agent

The skill `oxispec-write-test-plan` writes a plan with the person, links what it covers, reads it against the tests, and leaves approval to a person.

## What is not built

Plans have no levels as data: the levels are text. `--strict` reads requirements and risks, not the states of test cases; the release gate reads those.
