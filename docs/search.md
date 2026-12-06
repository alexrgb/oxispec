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
- **Languages.** `search:` in `.oxispec/config.yaml` says what the documents are written in. `document_languages` lists the codes (default `[en]`; the first is the language of a file that says nothing else). `paths` maps a glob to a language, the first match deciding, and `language: de` in the front matter of a file comes before it. A language the engine has a stemmer for (`ar da nl en fi fr de el hu it no pt ro ru es sv ta tr`) is matched by stems, so `Rückerstattung` finds `Rückerstattungen`; any other (`pl`) by whole words; `ja`, `zh` and `th`, written without spaces, by overlapping pairs of characters, so `営業日` finds `五営業日以内`, and a sentence is found when half of its pairs are in the text. A file's text is also matched as written, so a language that is not listed still finds its exact words. A query is read with the analyzers of every language listed. A one-character query in a script without spaces finds nothing. A change of `document_languages` or `paths` makes the index again at the next search.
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

`oxispec-stress search` ([stress.md](stress.md#search-facts-in-several-languages-among-many-documents)) puts three facts in each of eight languages among generated documents and asks 145 queries. The table says how many of three queries (one for an ID, a title or a name) were found in the first five results, and in brackets how many in first place. The table is for 10,000 documents; the found counts are the same at every size, and a few first-place counts are one higher at 100 and 1,000 (a word inside Japanese text, a French sentence).

| Kind of query | en | de | fr | es | ru | pl | ja | zh |
|---|---|---|---|---|---|---|---|---|
| Words of the text | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (3) | 3 (3) |
| Other forms of the words | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 0 | | |
| A word inside running text | | | | | | | 3 (2) | 3 (3) |
| A question as a sentence | 3 (3) | 3 (3) | 3 (1) | 3 (3) | 3 (2) | 3 (3) | 2 (2) | 1 (1) |
| A synonym | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A typo | 3 (0) | 3 (0) | 2 (0) | 3 (0) | 3 (0) | 3 (0) | | |
| An English query for a text in another language | | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| An ID | 1 (1) | | | | 1 (1) | | 1 (1) | |
| A `title:` of the front matter | 1 (1) | | | | | | | |
| A name from code | 2 (2) | | | | | | | |
| A document that is not a node | 1 (1) | | | | 1 (1) | | | |

Also found: a fact deep in a long document, and a German sentence in an English document. In all, 93 of 145 are found (94 on macOS: one French synonym shares a word with a text there and not on Linux, so the baseline does not count it) and 39 are first at 10,000 documents (74 and 25 after iteration 121; the stress test now lists all eight languages in the config, as step 4 of ADR-0007 asks).

Read the sentences and typos with care. They are found because some of their words are in the text: a sentence says `idle session`, and a typo misspells one word of three. That is a partial match, not an understanding of the question or a correction of the spelling. A synonym, a word in another language and a Polish word in another form still find nothing. Words of the text are found but never first, because the test has documents that repeat the words.

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index | Peak memory |
|---|---|---|---|---|---|---|
| 100 | 0.11 s | 0.014 s | 0.08 s | 0.015 s | 0.3 MB | 29 MB |
| 1,000 | 0.21 s | 0.075 s | 0.15 s | 0.075 s | 1.5 MB | 38 MB |
| 10,000 | 1.07 s | 0.21 s | 0.23 s | 0.16 s | 12.8 MB | 129 MB |
| 50,000 | 3.5 s | 0.49 s | 0.69 s | 0.60 s | 62.7 MB | 501 MB |

One run on one macOS machine, release build; the documents are short. Times from one run to the next differ by tens of percent, so compare only runs made one after the other: the run before iteration 121 had a first search of 0.66 s at 10,000 documents and 3.2 s at 50,000, and an index of 9.1 and 44.6 MB: reading every document by section costs a little time and about a fifth more space. [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md) accepts a step only when no cell gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile are under a second.

## Not built yet

Vector and hybrid search, related words, `query_languages`, search at a past revision, and filtering by access rules. Those come with the MCP server and the server mode. The `TextIndex` trait from the design is not extracted yet: there is one implementation, and the trait will be cut from it when a second one (Postgres or OpenSearch) is added.
