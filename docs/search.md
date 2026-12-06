# Search

`oxispec search` finds nodes by the words in them, with [tantivy](https://github.com/quickwit-oss/tantivy) as the engine.

```bash
oxispec search session timeout
oxispec search "idle administrator" --type requirement --status draft
oxispec search REQ-AUTH-0001          # IDs and file paths are searchable too
oxispec search postgres --json -n 5
```

- **All words have to match.** A quoted phrase matches in order. A stray quote or colon does not make a query fail: what parses is searched.
- **Ranking** is BM25. An ID match counts most, then a title match, then the text.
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

`oxispec-stress search` ([stress.md](stress.md#search-facts-in-several-languages-among-many-documents)) puts three facts in each of eight languages among generated documents and asks 145 queries. This is what search finds today, in the first five results (in first place in brackets). The cells are the same at 100, 1,000, 10,000 and 50,000 documents: 35 of 145 found, 6 in first place.

| Kind of query | en | de | fr | es | ru | pl | ja | zh |
|---|---|---|---|---|---|---|---|---|
| Words of the text | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 0 | 0 |
| Other forms of the words | 3 (0) | 0 | 3 (0) | 2 (0) | 0 | 0 | | |
| A word inside running text | | | | | | | 0 | 0 |
| A question as a sentence | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A synonym | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| A typo | 1 | 0 | 1 | 0 | 1 | 0 | | |
| An English query for a text in another language | | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| An ID | 1 (1) | | | | 1 (1) | | 1 (1) | |

Out of three queries each, except an ID, which is one. Also found: a name from code split by underscores (`get_user_name`) but not by capitals (`refundPayment`), a fact deep in a long document, and a German sentence in an English document. Not found: the `title:` of front matter, and a document that is not a node. Words of the text are found but never first, because the test has documents that repeat the words.

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index | Peak memory |
|---|---|---|---|---|---|---|
| 100 | 0.16 s | 0.013 s | 0.095 s | 0.018 s | 0.2 MB | 27 MB |
| 1,000 | 0.20 s | 0.061 s | 0.15 s | 0.10 s | 1.0 MB | 36 MB |
| 10,000 | 0.65 s | 0.25 s | 0.23 s | 0.26 s | 9.0 MB | 121 MB |
| 50,000 | 3.4 s | 0.49 s | 0.70 s | 0.61 s | 44.5 MB | 483 MB |

One run on one macOS machine, release build; the documents are short. A run of an earlier version of this test, with longer documents and while the machine was busy, took several times as long at 10,000 documents (first search 4.6 s), so read these times as an order of magnitude and compare only runs made one after the other. [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md) accepts a step only when no cell gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile are under a second.

## Not built yet

Vector and hybrid search, other languages' stemmers, search at a past revision, and filtering by access rules. Those come with the MCP server and the server mode. The `TextIndex` trait from the design is not extracted yet: there is one implementation, and the trait will be cut from it when a second one (Postgres or OpenSearch) is added.
