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
