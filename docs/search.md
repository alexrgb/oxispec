# Search

`oxispec search` finds nodes by the words in them, with [tantivy](https://github.com/quickwit-oss/tantivy) as the engine.

```bash
oxispec search session timeout
oxispec search "idle administrator" --type requirement --status draft
oxispec search REQ-AUTH-0001          # IDs and file paths are searchable too
oxispec search postgres --json -n 5
```

- **Nodes with every word come first.** When there are fewer than `--limit`, nodes with some of the words follow, marked `[partial]` in the text output and `"partial": true` in JSON, ranked by how well they match. A quoted phrase matches in order. A stray quote or colon does not make a query fail: what parses is searched.
- **Ranking** is BM25. An ID match counts most, then a title match, then the text.
- **Titles.** The heading, the `title:` of the front matter and the names of requirements are searched as titles. A node with no heading is shown under its `title:`, or the name of its first requirement.
- **Names from code.** `refundPayment` is found whole and by its parts (`refund payment`, `refund`); `HTTPServer` by `http server`. `snake_case` is split at the underscores.
- **English stemming.** `sessions` finds `session`. Other languages match on whole words only.
- **Filters.** `--type` and `--status` take exact values. Results show the ID, type, status, title, file and a snippet with the matched words in `**`.
- **Scope.** The working tree, as `check` sees it. Searching an old revision (`--at`) is not built yet.

## The index

The index is derived, and can be deleted at any time. It lives in `.oxispec/cache/search`, next to the [local index](format.md#local-index), and is brought up to date on every search: a node whose ID, type, status, title, owner or text changed is indexed again, a removed file is dropped, and nothing else is read. `--rebuild` starts over. A damaged index, or one written by a different tantivy version, is rebuilt without asking. With `--no-cache` the index is built in memory for that one search and nothing is written.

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

`oxispec-stress search` ([stress.md](stress.md#search-facts-in-several-languages-among-many-documents)) puts three facts in each of eight languages among generated documents and asks 145 queries. The table says how many of three queries (one for an ID, a title or a name) were found in the first five results, and in brackets how many in first place. The cells are the same at 100, 1,000 and 10,000 documents. At 50,000 three are lower, because more look-alike documents push the partial matches out of the first five: other forms in Russian 0, typos in German 1 and in French 1.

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

Also found: a fact deep in a long document, and a German sentence in an English document. Not found: a document that is not a node. In all, 72 of 145 are found (68 at 50,000 documents) and 23 are first, where before iteration 119 it was 35 and 6.

Read the sentences and typos with care. They are found because some of their words are in the text: a sentence says `idle session`, and a typo misspells one word of three. That is a partial match, not an understanding of the question or a correction of the spelling. A synonym, a word in another language and a word inside Japanese or Chinese text still find nothing. Words of the text are found but never first, because the test has documents that repeat the words.

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index | Peak memory |
|---|---|---|---|---|---|---|
| 100 | 0.12 s | 0.011 s | 0.094 s | 0.011 s | 0.2 MB | 27 MB |
| 1,000 | 0.16 s | 0.048 s | 0.12 s | 0.048 s | 1.0 MB | 36 MB |
| 10,000 | 0.66 s | 0.21 s | 0.23 s | 0.11 s | 9.1 MB | 122 MB |
| 50,000 | 3.2 s | 0.40 s | 0.51 s | 0.41 s | 44.6 MB | 489 MB |

One run on one macOS machine, release build; the documents are short. Times from one run to the next differ by tens of percent, so compare only runs made one after the other: the run before iteration 119 had a first search of 0.65 s at 10,000 documents and 3.4 s at 50,000. [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md) accepts a step only when no cell gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile are under a second.

## Not built yet

Vector and hybrid search, other languages' stemmers, search at a past revision, and filtering by access rules. Those come with the MCP server and the server mode. The `TextIndex` trait from the design is not extracted yet: there is one implementation, and the trait will be cut from it when a second one (Postgres or OpenSearch) is added.
