---
id: ADR-0006
type: adr
status: accepted
date: 2026-11-29
approved_by: alexrgb
approved_on: 2026-12-09
links:
  amends: [ADR-0005]
---
# ADR-0006: More node types, and types the project declares

## Context

Trying rc.10 on the documentation of a real product (141 files, 13 epics) showed what an agent can do and what oxispec cannot yet hold. An agent read the documents, wrote explicit `type` and `links` for 3,352 nodes, and `check` gave no errors. It also gave 1,697 warnings (`W001`, unknown node type) and a `coverage` that said 100% of nothing.

The kinds of document that had no type:

| Kind | Examples of IDs | Why no existing type fits |
|---|---|---|
| user story | `US-CNT-001` | `requirement` demands `SHALL` and scenarios, and its `user-story` profile is one profile for every requirement |
| use case | `UC-CNT-001` | no type |
| business rule | `BRL-COM-04` | most are one sentence, with no scenario |
| open question | `Q-053`, `Q-AI-5` | no type |
| threat | `T08` | `risk` demands likelihood, impact and status |
| epic | `EP-02` | `prd` is close but is a product document |
| plain statements | `BR-020`, `NFR-004`, `SEC-061` | a requirement without a scenario |

Other gaps met on the way: no link kind for "relates to" (`W004` once per node, 58 times), `coverage` and `trace` follow only `verifies` from code and tests (a test case that `verifies` a story does not count), a file with `id` and no `type` is a hard error with no way to leave templates out, and an ID must have two segments so `T06` cannot be one.

## Options

### 1. Only types the project declares

`config.yaml` gets `types:`, and a project says what it has. Nothing is added to the core. Every project that uses user stories declares the same thing again, and a typo in a type name is no longer caught by `W001`.

### 2. Only more built-in types

Add the common kinds to the core. A project with an unusual kind (`customer-journey`) still gets `W001`.

### 3. Both

Built-in types for the kinds that many projects have, and `types:` for the rest. A declared type is known, so it does not warn.

## Decision

**Option 3**.

1. **Built-in types:** `user-story`, `use-case`, `business-rule`, `open-question`, `threat`, `epic`, and `statement`, a numbered sentence that needs no scenario (a business requirement, a non-functional requirement, a security requirement). `statement` is a type, not a profile of `requirement`, because a profile belongs to a type and would apply to every requirement. Each has a profile (`oxispec formats list`) with the sections and fields it expects and none required, as `prd` and `risk` have.
2. **`types:` in the config** declares more: a name, a description, optional `statuses` and `fields`. A declared type is not `W001`. A node of a declared type with a status outside its list is a warning, as for built-in types.
3. **`relates-to`** joins the link kinds, as the neutral one, and `W004` is reported once per project and kind with the nodes that use it listed, not once per node.
4. **`coverage` and `trace`** count a node as covered when a node of a type that tests (`test-case`) links to it with `verifies`, as they count a test in code. With no nodes of the type being measured they print "n/a", not 100%.
5. **Discovery:** `ignore:` globs in the config keep templates and drafts out of node discovery, and a file with an `id` and no `type` is a warning that says which type its path would have, not an error, when `ignore` does not cover it.
6. **IDs:** an `ids:` pattern may be one segment (`T06`, `LLM08`), so the project's own shapes are valid. The default shape is unchanged.

The core is not changed beyond this: no new check about the content of the new types, because a project's own rules differ (a test for every story is policy, not format). A project that wants it declares it with `compliance`.

Each point is its own iteration and pull request. The acceptance test is the same product's documents: the agent run is repeated and the warnings of types are gone.

## Consequences

- ADR-0005 is amended: documents with the product's own shapes get types that fit them.
- A project's types can disagree with another's. That is the cost of `types:`; a shared set belongs in a workspace profile, not in the core.
- `statement` makes it easy to put a long requirement in a type that checks nothing. The `shall` profile stays the default for `requirement`, and the guide says which to choose.
- `coverage` changes its meaning only for projects that have `test-case` nodes linked with `verifies`; others read as before. The format version stays 1.
- The skill `oxispec-adopt-docs` can then end with no type warnings and with real coverage.
