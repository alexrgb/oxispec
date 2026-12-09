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
- **Languages.** `search:` in `.oxispec/config.yaml` says what the documents are written in. `document_languages` lists the codes (default `[en]`; the first is the language of a file that says nothing else). `paths` maps a glob to a language, the first match deciding, and `language: de` in the front matter of a file comes before it. A language the engine has a stemmer for (`ar da nl en fi fr de el hu it no pt ro ru es sv ta tr`) is matched by stems, so `Rückerstattung` finds `Rückerstattungen`; any other (`pl`) by whole words; `ja`, `zh` and `th`, written without spaces, by overlapping pairs of characters, so `営業日` finds `五営業日以内`, and a sentence is found when half of its pairs are in the text. A file's text is also matched as written, so a language that is not listed still finds its exact words. A query is read with the analyzers of every language listed in `document_languages` and `query_languages`. A one-character query in a script without spaces finds nothing. A change of `document_languages` or `paths` makes the index again at the next search.
- **Related words.** An agent can write translations, synonyms and word forms for a section, so that a query in another language, or in other words, finds it. They are kept in `.oxispec/search-words/<language>/` (commit them; they are not derived), apart from the documents, with the hash of the text they were written for. See [Related words](#related-words).
- **Filters.** `--type` and `--status` take exact values and ask for nodes, so a document that is not a node is not returned with them. Because the MCP server and `serve` pass the types a limited token may read, such a token never sees a document that is not a node. Results show the ID, type, status, title, file, section, line and a snippet with the matched words in `**`.
- **Scope.** The working tree, as `check` sees it. Searching an old revision (`--at`) is not built yet.

## Related words

`search.query_languages` in the config lists the languages people search in besides those of the documents (`document_languages`). A query is read in every one of them: each has its own stemmer, or whole words when the engine has none.

```bash
oxispec search-words list --limit 20      # sections with no words, or old ones, once for each language
oxispec search-words list --language es --state all --json
oxispec search-words add words.json       # or read from the input
```

`list` prints, for each section and each language of the project, the file, the headings, the line, the `hash` of the text and the text, and says how many sections have no words, old words or current words. An agent writes words for the sections it was given and sends them with `add`, in a JSON array: `[{"path": "docs/a.md", "language": "en", "section": "Cache > Decision", "part": 0, "hash": "…", "words": ["refund", "money back"]}]`. A section is named by its headings and by `part`, which is 0 unless a long section was cut. `add` keeps nothing, and says what to list again, when one entry is for a language the project does not list, a file that is not searched, a section that is not there, or a text that changed since it was listed. Words are cleaned: at most 40 for a section and 60 characters each. The `oxispec-write-search-words` skill tells an agent how to do this and how to ask again with other words when a search finds little. Which agent does it, a local one or an external one, is the operator's choice: oxispec runs no model.

The words are indexed with a weight of half the text's, in the analyzer of their language, and are never shown as the text of a section. When the text of a section changes, its words become `old`: they are still used, and `list` offers the section again. Missing or old words never fail `check`. A words file that is added or edited makes the next search read only the document it is for again.

## Vectors

Search by words does not find a section that says the same thing in other words, or in another language, unless an agent wrote related words for it. Vectors are the other way: a model turns each section and the query into a list of numbers, and the sections near the query are added to the results. They are optional, off until set up, and made only when asked for.

```yaml
# your own settings, not the project's: ~/.config/oxispec/config.yaml (%APPDATA%\oxispec\config.yaml on Windows)
embedding:
  command: [oxispec-embed, ollama]   # a program and its arguments, run without a shell
  model: bge-m3                      # passed to the command in OXISPEC_MODEL
  min_similarity: 0.5                # optional: a section found only by its vector needs at least this cosine
```

```bash
oxispec index --vectors --dry-run    # how many sections would be sent, and how many characters; sends none
oxispec index --vectors              # make the vectors that are missing or old
oxispec search "how long do refunds take"
```

- **The command is the user's.** It is read only from the user's own file (or the file named by `OXISPEC_USER_CONFIG`), never from `.oxispec/config.yaml`, so a repository cannot make oxispec run a program or send its text anywhere. `oxispec` itself speaks to no model and links no model code.
- **The protocol** is open: the command reads one JSON line `{"id", "kind", "text"}` for each text on its input (`kind` is `section` or `query`) and writes one line `{"id", "vector"}` for each. Any program in any language works. `oxispec-embed ollama` is one, released with oxispec: it asks a model served by [Ollama](https://ollama.com) (`OLLAMA_HOST`, default `http://localhost:11434`), and `oxispec-embed openai` asks OpenAI's `/embeddings` API or any service that speaks it (`OPENAI_BASE_URL`, default `https://api.openai.com/v1`; the key is `OPENAI_API_KEY` in the environment, never in a file oxispec reads). It needs no interpreter, and speaks https with rustls.
- **Made on request.** `index --vectors` says how many sections it will send, then sends them 256 at a time and keeps what it made after each batch, so a run that stops loses nothing. It makes only the sections that are new or changed, drops those that are gone, and makes everything again when the command or the model changes (`--rebuild` forces it). A search never makes vectors of the documents; it makes the vector of the query, and only in a project that has vectors made by the command now set. If the command fails, the search warns and returns the results by words.
- **Merged by rank.** The files nearest the query and the results by words are merged by reciprocal rank fusion. A file in both lists goes up; one that only its vector found is added, marked `[similar]` in the text and `"semantic": true` in JSON. `--type` and `--status` apply to it. `--no-vectors` leaves vectors out of one search. A model that spreads widely returns something for every query: `min_similarity` cuts those, and has no default because models differ.
- **Where they are.** `.oxispec/cache/vectors`: a list of the sections and a flat file of numbers, which is read in full for each query. At 10,000 documents with 256 numbers each that is 24 MB and a few milliseconds; a model of 1,024 numbers is four times that.
- **Worth it or not** depends on the model and the project. [What a real model finds](#what-a-real-model-finds) has one measurement.

The skill `oxispec-setup-vectors` has an agent ask whether the model is local or external, say that an external service receives the text of the documents and wait for a yes, write the settings, try them and run the indexing.

### What a real model finds

[bge-m3](https://ollama.com/library/bge-m3) (1.2 GB, 1,024 numbers) served by Ollama on an Apple M1 Pro, through `oxispec-embed ollama`, on the 145 queries of [the next section](#languages-and-kinds-of-query). How many were found:

| Documents | Related words | By words | With vectors too |
|---|---|---|---|
| 100 | written | 141 | 145 |
| 1,000 | written | 141 | 144 |
| 10,000 | written | 134 | 144 |
| 100 | none | 95 | 128 |
| 1,000 | none | 95 | 119 |

- Vectors help most where there are no related words: an English query for a text in another language goes from 1 of 21 to 19 of 21 at 100 documents (11 at 1,000), and a synonym from 1 of 24 to 12.
- Related words still do more than vectors: with them and no vectors 141 are found at 1,000 documents, with vectors and without them 119. Together they find the most.
- Vectors do not find a Polish word in another form without related words, in this test.
- A few cells get a little worse, because the results by vectors take places: at 10,000 documents one Spanish typo drops out of the first five, and a few answers move from first place to lower. In all, first places go from 66 to 67.

| Documents | Making the vectors | Size | Query, 95th percentile, by words | With vectors |
|---|---|---|---|---|
| 100 | 13 s | 1.1 MB | 0.014 s | 0.04 s |
| 1,000 | 57 s | 8.8 MB | 0.07 s | 0.10 s |
| 10,000 | 8 min 50 s | 86 MB | 0.16 s | 0.26 s |

The documents of the test are short, so a real project with the same number of files has more sections and takes longer. `oxispec index --vectors --dry-run` says how many.

```bash
./target/release/oxispec-stress search --model bge-m3                      # needs Ollama with the model
./target/release/oxispec-stress search --model bge-m3 --no-related-words
```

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
| Other forms of the words | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (0) | 3 (3) | | |
| A word inside running text | | | | | | | 3 (2) | 3 (3) |
| A question as a sentence | 3 (3) | 3 (3) | 3 (1) | 3 (3) | 3 (2) | 3 (3) | 2 (2) | 1 (1) |
| A synonym | 3 (2) | 3 (3) | 3 (3) | 3 (3) | 3 (3) | 3 (3) | 3 (3) | 3 (3) |
| A typo | 3 (0) | 3 (0) | 2 (0) | 3 (0) | 3 (0) | 3 (0) | | |
| An English query for a text in another language | | 1 | 2 | 3 | 1 | 2 | 2 | 1 |
| An ID | 1 (1) | | | | 1 (1) | | 1 (1) | |
| A `title:` of the front matter | 1 (1) | | | | | | | |
| A name from code | 2 (2) | | | | | | | |
| A document that is not a node | 1 (1) | | | | 1 (1) | | | |

Also found: a fact deep in a long document, and a German sentence in an English document. In all, 134 of 145 are found and 66 are first at 10,000 documents (141 at 100 and 1,000; 93 and 39 after iteration 122, which had no related words).

The rows for forms in Polish, synonyms and English queries are measured **with related words**: the test writes, as an agent that followed the skill would, a synonym and another form in the language of each document that holds a fact, and the English words for the documents in the other languages ([Related words](#related-words)). The generated filler has none, since an agent does not read 50,000 documents; a project gets as much as its agent has written. An English query is asked for 20 results, because the same fact is written in eight languages and five results cannot hold all of them; with 10,000 documents the other English documents about it crowd some out, which is why it is 1 to 3 there and 3 at 100 documents.

Read the sentences and typos with care. They are found because some of their words are in the text: a sentence says `idle session`, and a typo misspells one word of three. That is a partial match, not an understanding of the question or a correction of the spelling. Without related words a synonym, a word in another language and a Polish word in another form still find nothing; the answer to that is the words an agent writes, not the engine. Words of the text are found but never first, because the test has documents that repeat the words.

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index | Peak memory |
|---|---|---|---|---|---|---|
| 100 | 0.10 s | 0.013 s | 0.09 s | 0.015 s | 0.3 MB | 29 MB |
| 1,000 | 0.24 s | 0.071 s | 0.15 s | 0.073 s | 1.5 MB | 37 MB |
| 10,000 | 1.21 s | 0.19 s | 0.23 s | 0.15 s | 13.0 MB | 128 MB |
| 50,000 | 5.5 s | 0.48 s | 0.70 s | 0.52 s | 63.5 MB | 501 MB |

One run on one macOS machine, release build; the documents are short. Times from one run to the next differ by tens of percent, so compare only runs made one after the other: the run before iteration 121 had a first search of 0.66 s at 10,000 documents and 3.2 s at 50,000, and an index of 9.1 and 44.6 MB: reading every document by section costs a little time and about a fifth more space. [ADR-0007](../specs/adr/0007-search-by-section-with-words-and-vectors-from-the-operators-tools.md) accepts a step only when no cell gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile are under a second.

## Not built yet

Other stores for vectors than a flat file, search at a past revision, and filtering by access rules. Those come with the MCP server and the server mode. The `TextIndex` trait from the design is not extracted yet: there is one implementation, and the trait will be cut from it when a second one (Postgres or OpenSearch) is added.
