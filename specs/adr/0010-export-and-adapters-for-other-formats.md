---
id: ADR-0010
type: adr
status: proposed
date: 2026-12-11
---
# ADR-0010: Export, and adapters for other formats

## Context

Specifications have readers who do not use git or a terminal: a customer who has to agree to them, an auditor who wants them as they were at a release. And other products, such as a test management system, want to read them.

`oxispec site` writes HTML, and `--json` of `read` and `show` gives parts of the graph. Neither is made for this. A program that wants the scenarios of a requirement has to split its markdown itself, and know every form a scenario can take. `read` is arranged by functionality, so one requirement can come back under two names, and a requirement whose ID has no domain, outside a folder, is not listed.

## Options

1. **Each format in the oxispec binary.** One thing to install. Every new format, and every change another product makes to its own, needs a release of oxispec, and the binary carries what most users never run.
2. **Each product reads the files or the commands we have.** No work here. Each one writes its own parser of our format, and breaks when it changes.
3. **One export, and small programs that turn it into a format.** oxispec says what the specifications hold, once. A program for each format reads that.

## Decision

Option 3.

### The export

`oxispec export --json` writes the project, or a part of it, as one document with a `schema_version`:

- where it comes from: the version of oxispec, the commit, and the `specs-v*` tag on it when there is one;
- every node: ID, type, status, title, path, aliases, links, and its text in markdown;
- for a requirement, each `### Requirement:` block with its statement, and each scenario with its name, anchor and text, already split.

`--type`, `--status` and `--domain` narrow it. Its fields follow the rule of machine output: adding one is not a breaking change, removing or renaming one raises `schema_version`.

### Adapters

An adapter is a program that reads the export on its input and writes a file, or sends it somewhere:

```sh
oxispec export --json | oxispec-export-docx --out specs.docx
```

It uses only the export, never the files of the project or the code of oxispec, so anyone can write one in any language. Ours live in this repository under `adapters/`, in TypeScript, each with its own version, tests and release, and are published to npm. Installing oxispec installs none of them.

Data goes one way. Nothing an adapter makes is read back into the specifications.

### The first adapter: Word

`oxispec-export-docx` writes a `.docx` file for a reader of documents:

- a first page with the name of the project, the commit or tag, and the date;
- a table of contents;
- a chapter for each functionality, and in it each requirement with its ID, status, statement and scenarios;
- the other types of nodes, when the export has them, in chapters of their own;
- headings, lists, tables and code of the markdown as the styles of Word. A diagram stays as its source text.

A PDF is made from that file by Word or a similar program; there is no adapter for PDF now.

## Steps

Each is its own pull request.

1. `oxispec export`, with its requirements, tests and documentation.
2. The Word adapter, with its tests in CI.
3. Publishing adapters: a tag and a workflow of their own.

CSV and an adapter for a test management system come after, each when someone is there to try it.

## Consequences

- The export is one more public surface to keep stable.
- The repository gets TypeScript outside the web app of ADR-0009, and its dependencies have to be watched for advisories.
- Someone who wants a Word file needs Node and installs a second package.
- An adapter and oxispec have separate versions, so an adapter has to say which `schema_version` it reads, and refuse another with a clear message.
