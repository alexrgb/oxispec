# Search

`oxispec search` finds documents by the words in them, section by section, with [tantivy](https://github.com/quickwit-oss/tantivy) as the engine.

```bash
oxispec search session timeout
oxispec search "idle administrator" --type requirement --status draft
oxispec search REQ-AUTH-0001          # IDs and file paths are searchable too
oxispec search postgres --json -n 5
```

- **Sections.** Every markdown document below `docs_dir` that `ignore:` does not leave out is indexed, a node or not, with one entry for each heading (a `#` inside a code fence is not a heading; a section over 2,000 characters is cut at blank lines). A result is the best section of a file, and names the file, the headings that lead to it (`Cache > Decision`) and the line where it starts. A node has its `id` and `type` in the result; a document that is not a node has neither, so a program that reads `id` has to allow for its absence. Documents outside `docs_dir`, such as the README, are not searched.
- **Nodes with every word come first.** When there are fewer than `--limit`, results with some of the words follow, marked `[partial]` in the text output and `"partial": true` in JSON, ranked by how well they match. A quoted phrase matches in order. A stray quote or colon does not make a query fail: what parses is searched.
- **Ranking** is BM25. An ID match counts most, then a title match, then the text.
- **Titles.** The heading, the `title:` of the front matter and the names of requirements are searched as titles. A node with no heading is shown under its `title:`, or the name of its first requirement.
- **Names from code.** `refundPayment` is found whole and by its parts (`refund payment`, `refund`); `HTTPServer` by `http server`. `snake_case` is split at the underscores.
- **English stemming.** `sessions` finds `session`. Other languages match on whole words only.
- **Filters.** `--type` and `--status` take exact values and ask for nodes, so a document that is not a node is not returned with them. Because the MCP server and `serve` pass the types a limited token may read, such a token never sees a document that is not a node. Results show the ID, type, status, title, file, section, line and a snippet with the matched words in `**`.
- **Scope.** The working tree, as `check` sees it. Searching an old revision (`--at`) is not built yet.

## The index

The index is derived, and can be deleted at any time. It lives in `.oxispec/cache/search`, next to the [local index](format.md#local-index), and is brought up to date on every search: a node whose ID, type, status, title, owner or text changed is indexed again, a document that is not a node is indexed again when its size or its time of change differs, a removed file is dropped, and nothing else is read. `--rebuild` starts over. A damaged index, or one written by a different tantivy version, is rebuilt without asking. With `--no-cache` the index is built in memory for that one search and nothing is written.

Measured on 20,000 requirement files (80 MB of text, macOS, release build):

| | Time |
|---|---|
| First search: parse every file, build both indexes | 4.5 s |
| Search with nothing changed | 0.35 s |
| Search by ID | 0.22 s |
| After editing 50 files | 0.5 s |
| `--rebuild` with a warm graph cache | 1.5 s |
| Size of the search index | 12 MB |

The first line is dominated by parsing the files, which `check` pays too. Search adds a second or two to it.

## Languages and kinds of query

`oxispec-stress search` ([stress.md](stress.md#search-facts-in-several-languages-among-many-documents)) puts three facts in each of eight languages among generated documents and asks 145 queries. The table says how many of three queries (one for an ID, a title or a name) were found in the first five results, and in brackets how many in first place. The cells are the same at 100, 1,000, 10,000 and 50,000 documents.

| Kind of query | en | de | fr | es | ru | pl | ja | zh |
|---|---|---|---|---|---|---|---|---|
| Words of the text | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 0 | 0 |
| Other forms of the words | 3 (0) | 0 | 3 (0) | 3 (0) | 1 (0) | 0 | | |
| A word inside running text | | | | | | | 0 | 0 |
| A question as a sentence | 3 (3) | 3 (3) | 3 (1) | 3 (3) | 3 (2) | 3 (3) | 0 | 0 |
| A synonym | 0 | 0 | 1 (0) | 0 | 0 | 0 | 0 | 0 |
| A typo | 3 (0) | 3 (0) | 2 (0) | 3 (0) | 3 (0) | 3 (0) | | |
| An English query for a text in another language | | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| An ID | 1 (1) | | | | 1 (1) | | 1 (1) | |
| A `title:` of the front matter | 1 (1) | | | | | | | |
| A name from code | 2 (2) | | | | | | | |
| A document that is not a node | 1 (1) | | | | 1 (1) | | | |

Also found: a fact deep in a long document, and a German sentence in an English document. In all, 74 of 145 are found and 25 are first, where before iteration 119 it was 35 and 6 (iteration 121 added the two documents that are not nodes).

Read the sentences and typos with care. They are found because some of their words are in the text: a sentence says `idle session`, and a typo misspells one word of three. That is a partial match, not an understanding of the question or a correction of the spelling. A synonym, a word in another language and a word inside Japanese or Chinese text still find nothing. Words of the text are found but never first, because the test has documents that repeat the words.

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index | Peak memory |
|---|---|---|---|---|---|---|
| 100 | 0.10 s | 0.013 s | 0.085 s | 0.014 s | 0.2 MB | 27 MB |
| 1,000 | 0.22 s | 0.082 s | 0.16 s | 0.083 s | 1.3 MB | 37 MB |
| 10,000 | 0.81 s | 0.23 s | 0.26 s | 0.17 s | 11.2 MB | 127 MB |
| 50,000 | 3.9 s | 0.54 s | 0.69 s | 0.60 s | 55.6 MB | 488 MB |

One run on one macOS machine, release build; the documents are short. Times from one run to the next differ by tens of percent, so compare only runs made one after the other: the run before iteration 121 had a first search of 0.66 s at 10,000 documents and 3.2 s at 50,000, and an index of 9.1 and 44.6 MB: reading every document by section costs a little time and about a fifth more space. [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md) accepts a step only when no cell gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile are under a second.

## Not built yet

Vector and hybrid search, other languages' stemmers, search at a past revision, and filtering by access rules. Those come with the MCP server and the server mode. The `TextIndex` trait from the design is not extracted yet: there is one implementation, and the trait will be cut from it when a second one (Postgres or OpenSearch) is added.
