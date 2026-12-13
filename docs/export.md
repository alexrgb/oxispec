# Export

`oxispec export` writes the nodes of a project as one document, for a program that needs more than `oxispec read --json` gives: every type of node (decisions, test cases, risks), the links between them, and the text. Only JSON is built. PDF is planned in [ADR-0011](../specs/adr/0011-export-to-json-and-pdf.md), made by a browser from the print view of the web app, and is not built yet.

```bash
oxispec export --out docs/project.json
```

## What is exported

With no choice, every node of the project, ordered by ID. A choice narrows it, and the choices combine:

| Choice | Meaning |
| --- | --- |
| `ID ...` | These nodes. An alias of a node is accepted and exported under the node's own ID. |
| `--type TYPE` | Only nodes of this type, such as `requirement` or `adr`. |
| `--functionality NAME` | Only the requirements of this functionality: the folder of the requirements, or the domain of their IDs. |
| `--product NAME` | A product of a monorepo. |

A choice that selects nothing fails with a message and writes no document. For a functionality that no requirement has, the message names the functionalities there are.

## The document

```json
{
  "schema_version": 1,
  "nodes": [
    {
      "id": "REQ-AUTH-0001",
      "type": "requirement",
      "title": "Admin session timeout",
      "status": "accepted",
      "path": "oxispec/requirements/auth/admin-session-timeout.md",
      "links": {"decided-by": ["ADR-0001"]},
      "incoming": [],
      "text": "### Requirement: ...",
      "blocks": [{"name": "...", "statement": "...", "scenarios": [{"name": "...", "anchor": "S1", "text": "..."}]}]
    }
  ]
}
```

- `title`, `status`, `path` (with `/` on every system), `links`, `incoming` (the nodes that link to this one, with the kind of link), `text` (the file without its front matter) and `blocks` are in every node. `blocks` is empty for a node with no requirements, and for one with requirements it is the same as in `read --json`: each requirement and each scenario on its own.
- The other fields of the front matter (`owner`, `date`, `severity`, `aliases`, and so on) are there when the node has them, and left out when it has not.
- `--with-trace` adds `code` (where the node is implemented) and `tests` (where it is verified), each with the path, the line and the function. It needs the module `tests`.
- A node that is a row of a table or a section of a document has as its `text` the lines of that part.

## Where it goes

`--out FILE` writes the document to the file, creates its folder, and prints the path. With no `--out` the document is printed on standard output.

The document has a `schema_version`, and the shape above is kept as the API of [mcp.md](mcp.md) is: a field is added, not renamed or removed, within a version.

## PDF

```bash
oxispec export --format pdf --out spec.pdf
oxispec export --format pdf --functionality billing --out billing.pdf
oxispec export --format pdf REQ-AUTH-0001 --out one.pdf --theme dark
```

The PDF is the print view of the [web app](web.md#printing-and-pdf), printed by a headless **Chrome, Chromium or Edge**. It has a cover (the name of the project, the date and the revision), a table of contents, and each node on a page of its own, in the order of the menu. Nothing is added to the program: the command serves the app on this machine, with a token of its own that lives as long as the command, has the browser open the print view, waits until it says that every node is in, prints, and stops the server and the browser. No network other than the loopback is used, nothing is left running, and nothing is written to the project. The sandbox of the browser is not turned off.

- **What is printed:** every node, one node (give one ID), `--type`, or `--functionality` (the requirements in a folder of that name). More than one ID, and `--with-trace`, are refused; so is a choice that selects nothing, and a PDF with no `--out`.
- **The browser** is the one named by `--browser PATH` (a path, or a name on the path), else by `browser:` under `web:` in `.oxispec/config.yaml`, else the first Chrome, Chromium or Edge in the usual places of the system. When there is none the command exits with code 2 and says so, and writes no file.
- **The theme** is `--theme NAME`, a shipped theme (`light`, `dark`) or one of the project's [themes](web.md#themes-of-a-project). Without it the page is light. The margin and the size of the text are the tokens `--print-margin` and `--print-font-size` of the theme.
- **The command reads the working tree with full access;** a token with limited types applies to the app and the API, not to this command.
- **It gives up** when the browser does not start or the print view is not ready in two minutes, stops the browser, and writes no file. The file is written whole or not at all.
- A browser that must run without its sandbox (a container that runs as root) is not supported by a flag; name a small program of your own that starts the browser with the flags it needs, and give that to `--browser`.
