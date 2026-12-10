---
id: ADR-0009
type: adr
status: accepted
date: 2026-12-10
approved_by: alexrgb
approved_on: 2026-12-10
---
# ADR-0009: A web app served by oxispec

## Context

`oxispec site` writes static pages. A reader gets lists of nodes, a filter by ID and title on the first page, and links between pages. There is no menu on a page, no search of the text, and nothing that shows how the documents, the code and the tests fit together.

The engine already does what a reader is missing: `search` reads the text by section, in the languages of the project, with related words and vectors (ADR-0007), and `trace` and `coverage` know which code implements a requirement and which tests verify it. A static page cannot ask it. A search written to run in the browser would be a second, weaker one, and would have to send every document to the reader.

`oxispec serve` already runs an HTTP server that holds the graph in memory, with tokens, limits by type and an audit log (`/mcp` only).

## Options

1. **Make the static site richer.** No server to run. Search is a second engine in the browser, without stems, related words or vectors, and it does not hold large projects.
2. **A Next.js application.** Pages rendered on a server. Whoever runs it needs Node and a second server beside oxispec, and the access rules would be written twice.
3. **A React application served by oxispec.** Built once into plain files that the `oxispec` binary carries. It asks the same process for everything over a JSON API. Nothing to install beside oxispec.

## Decision

Option 3: React and TypeScript, built with Vite.

### The server

`oxispec web` starts a server for the person at the machine: it listens on the loopback address only, makes a token that lives as long as the process, and prints the address that opens the app with it. `oxispec serve` serves the same app and API to a team, with the tokens, type limits, audit log and TLS rule it has now.

The API is **read-only**: the tree of nodes, one node with its links, code and tests, search, and the structure of the project. What a token may not read is left out before searching and counting, not after.

### What a reader gets

- A menu of the documents on every page, with the path to the page and the previous and next one.
- Search from every page, by the engine of `oxispec search`: the languages of the project, related words, vectors where set up, filters by type and status, the matched words marked.
- On a requirement, the code that implements it and the tests that verify it.
- A view of the structure: coverage of each area, and from an area to its files of code and tests.

The app shows the working tree, and a change to a file shows on the next page opened.

### Languages

The interface is translated, one file of texts for each language, with English as the one that is always complete. It opens in the language of the browser when there is a translation and the project lists that language for documents or queries, and in English otherwise; the reader can change it. The first translations are the languages the stress test of search writes in. The documents are shown as written; nothing translates them.

### The static site stays

`oxispec site` is still how specifications are published to a place with no server, and how an old release is kept. It does not change.

## Steps

Each is its own pull request.

1. The JSON API, with the access rules and their tests.
2. The app: menu, a page of a node, `oxispec web`, and the files built into the binary.
3. Search.
4. The structure view.
5. Translations.

## Consequences

- The repository gets a second language and its tools. Working on the app needs Node; building or installing oxispec does not, so the built files are committed, and CI fails when they differ from the source.
- The binary grows by the size of the app.
- The JSON API is one more public surface to keep stable.
- Dependencies of the app have to be watched for advisories, as those of the Rust code are.
- There are two ways to read specifications in a browser, and a feature of one does not appear in the other by itself.
