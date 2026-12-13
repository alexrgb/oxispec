---
id: ADR-0011
type: adr
status: accepted
date: 2026-12-12
approved_by: alexrgb
approved_on: 2026-12-12
links:
  amends: [ADR-0009]
---
# ADR-0011: Export to JSON and PDF

## Context

Until now a person who wanted the documentation as a file asked an agent to make it, and a program read `oxispec read --json`. That is enough for one requirement or a functionality, and not for these:

- A **document for someone with no access to the tool**: a customer, an auditor, a signature. It has to be a file that looks the same everywhere, and PDF is what is sent.
- **All of the project, or a chosen part, as data**, for a program that needs more than requirements: decisions, test cases, risks and the links between them. `read --json` covers the requirements of one functionality.
- A **PDF from the page**, by a person who is reading, with no command to run.

The web app of ADR-0009 shows the documentation in a theme (ADR-0010). A PDF should look like the page and take the theme's colours and type; one made by another program would look like another product.

## Options

1. **Keep asking an agent.** Nothing to build. The result differs each time, and it cannot be run in CI or on every release.
2. **A PDF drawn by oxispec itself,** with a library in the binary (Typst, or a lower-level PDF writer). Self-contained and the same on every machine. The binary grows by some tens of megabytes of dependencies and a slower build, and the PDF has a look of its own that no theme reaches.
3. **A PDF printed by a browser** from the app's own print view. The same look as the page and the theme, with nothing added to the binary. It needs a Chromium-based browser on the machine that makes the file.

## Decision

JSON from the engine, PDF through a browser. Option 3 for PDF; a library in the binary can be added later for machines with no browser, if someone asks.

### JSON

`oxispec export --format json` writes a document with `schema_version` and, for each node chosen: `id`, `type`, `title`, `status`, `path`, the other front matter fields, `links`, `incoming`, the text, and for a node with requirements the `blocks` of `read --json` (each requirement and scenario on its own). `--with-trace` adds the code and the tests that implement and verify it.

### What to export

Both formats take the same choice: node IDs, `--type`, `--functionality NAME`, or the whole project; the default is the whole project. The order is the one of the tree in the app. Output goes to `--out FILE`, or standard output for JSON.

### The print view

The app has a print view of what is chosen: a cover with the project's name, the date and the revision, a table of contents made from the headings, then each node, with page breaks between them and no menu, search or buttons. It is made with `@page` and `@media print` rules that use the tokens of ADR-0010, so a theme can set the type, the colours and the margins of a printed page. A theme may ship its own print values, and the light theme is used when none is chosen. Links inside the project become links inside the document.

### PDF from the page

A "Save as PDF" button on a page opens the browser's print dialog on the print view of that page, or of the functionality or the whole project, as the reader chooses. The file is the browser's, and what the reader may see is what the token allows, because the print view reads the same API.

### PDF by a command

`oxispec export --format pdf --out FILE` starts the server of the app on the loopback address with a token that lives as long as the command, opens the print view in a headless browser, writes the PDF and stops both. No network other than the loopback is used, and nothing is left running.

- **The browser** is found among the usual places for Chrome, Chromium and Edge, or named with `--browser PATH` or `web: browser:` in the config. The sandbox of the browser is not turned off.
- **The theme** is chosen with `--theme NAME`, from a shipped theme or one of the project.
- **When there is no browser** the command exits with code 2 and says how to name one. It does not write a half file.
- **The command is local**, so it reads the working tree with full access. A token with limited types applies to the page and the API, not to this command.
- **Waiting for the page.** The app loads its data after the page opens, so the command must wait until the print view says it is ready before it prints. How is for the step that builds it; the test is a PDF with every node of a project in it.

### Not decided here

Other formats (Word, a table, a markdown bundle) and adapters for products stay as decided when the question was last asked: not built, until a request that an agent or `export --format json` cannot meet.

## Steps

Each is its own pull request.

1. `oxispec export --format json`, with the choice of nodes, and its requirements and tests. It needs no app.
2. The print view and the button in the app, once the app has pages (steps 2 and 3 of ADR-0009).
3. `oxispec export --format pdf`. Built: the command serves the app with a session token while it runs, starts the browser with its DevTools port and talks to it over a WebSocket on the loopback address, waits for the print view's ready mark (`data-state="ready"`, with the style sheets and the named theme in place), and prints with the background. A PDF of one node, a type, a functionality or the whole project; `--theme` is a `theme=` in the address of the print view.

## Consequences

- A PDF is the same as the page, in the theme the project chose, with no second design to keep.
- A machine with no browser cannot make a PDF by the command; the page and the JSON are not affected. CI that makes PDFs needs a browser in the image.
- The JSON export is one more public surface, with its own `schema_version`, kept as the API is.
- Driving a browser from a command depends on how the browser takes its flags; they change between versions, and the test has to run against a real one.
- The print view is one more thing every component has to look right in, and the gallery of ADR-0010 shows it.
