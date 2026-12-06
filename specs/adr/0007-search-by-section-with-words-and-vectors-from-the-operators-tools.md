---
id: ADR-0007
type: adr
status: accepted
date: 2026-12-05
approved_by: alexrgb
approved_on: 2026-12-06
---
# ADR-0007: Search by section, with words and vectors from the operator's tools

## Context

`oxispec search` finds nodes by their words. It is made for English: one English stemmer, words split at spaces and punctuation, and every word of the query has to match.

A stress test put three facts, written in each of seven languages (English, German, French, Spanish, Polish, Japanese and Chinese), among generated documents, and asked 102 queries. It was run with 100, 1,000, 10,000 and 50,000 documents. At every size the expected document was in the first five results for 23 queries.

| Kind of query | en | de | fr | es | pl | ja | zh |
|---|---|---|---|---|---|---|---|
| Words of the text | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 | 0/3 | 0/3 |
| Other forms of the words | 3/3 | 0/3 | 3/3 | 2/3 | 0/3 | | |
| A word inside running text | | | | | | 0/3 | 0/3 |
| A question as a sentence | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |
| A synonym | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |
| An English query for a text in another language | | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |

| Documents | First search | Nothing changed | After editing 1% | Query, 95th percentile | Index |
|---|---|---|---|---|---|
| 100 | 0.19 s | 0.03 s | 0.16 s | 0.07 s | 0.1 MB |
| 1,000 | 0.47 s | 0.09 s | 0.26 s | 0.18 s | 0.9 MB |
| 10,000 | 4.6 s | 0.63 s | 0.92 s | 0.57 s | 8.3 MB |
| 50,000 | 13.6 s | 0.67 s | 0.80 s | 0.69 s | 41 MB |

Release build on one macOS machine, one run; the documents are short. Every expected document that was found was ranked first, so these documents do not test ranking hard enough.

A smaller test showed three more gaps: a name from code is not found by its parts (`refund payment` for `refundPayment`), a `title:` in front matter is not searched, and a document without front matter is not indexed.

## What is asked

- Search inside documents, down to the section.
- Several documentation languages in one project, and several other languages that people search in. English is the default.
- Search by meaning, with vectors.
- Whoever runs the project chooses between a local and an external agent or model.

Section 9 of the design already has vectors as an optional addition to BM25, with embedding providers built into oxispec.

## Options

### Where vectors come from

1. **Providers built into oxispec:** a local model and adapters for hosted services. It works out of the box, but oxispec then ships or downloads models, holds API keys, makes network calls and follows every provider's API.
2. **Only a skill for the agent.** An agent can rewrite a query and read results, but a chat agent does not produce vectors, so this alone gives no search by meaning.
3. **A command the operator configures.** oxispec sends texts to it and reads vectors back. A local model or a hosted service stands behind it, as the operator chooses. A skill helps an agent set it up.

### Where words of other languages come from

1. **At search time only:** the agent that searches translates and expands the query. Nothing is stored, and a person who searches without an agent gets nothing from it.
2. **Written into the project:** an agent writes related words for each section, and the index reads them. Every search gains, but there is more to keep up to date and to review.

## Decision

Option 3 for vectors, and both options for words. Search by words works without a model and without a network. Each layer below adds to the one before and can be left out.

### 1. The unit of search is a section

Every Markdown document under `docs_dir` that `ignore:` does not leave out is indexed, node or not, one entry for each heading section. A long section is split at paragraphs. A result names the file, the headings that lead to the section, its line, and the node ID when the file is a node. Titles come from `title:` in front matter, the first heading and the names of requirements. A name from code is indexed whole and by its parts.

### 2. Partial matches

Results that have every word come first. When they are fewer than the limit, sections that have some of the words follow, marked as partial.

### 3. Languages

```yaml
search:
  document_languages: [en, de]   # what documents are written in; [en] when absent
  query_languages: [es, ja]      # other languages people search in
  paths:
    'docs/de/**': de             # which documents are in which language
```

A document's language is its `language:` in front matter, else the first match in `paths`, else the first of `document_languages`.

Each language gets the best the engine can do for it:

- **A language with a stemmer** in the engine is stemmed.
- **A language without one** is matched by whole words; its word forms come from related words (below).
- **A language written without spaces**, such as Japanese or Chinese, is split into overlapping pairs of characters.

Every section is also indexed without stemming, so that exact words are found even in a section that mixes languages or has the wrong language declared. A query is read once for each configured language.

### 4. Related words, written by an agent

For each section and each configured language, an agent may write translations, synonyms, related terms and, where there is no stemmer, word forms. They are kept in git under `.oxispec/search-words/<language>/`, apart from the documents, with a hash of the section they were written for. The index reads them with a lower weight than the text and never shows them as the text of a document.

oxispec lists, for each language, the sections whose words are missing or older than the section, and takes new words back. A skill tells an agent how to write them, and how to expand a query that finds little. Which agent does it, local or external, is the operator's choice. Old words are still used; missing or old words never fail `check`.

### 5. Vectors, from a command

With an embedding command configured, oxispec sends it sections and queries as JSON lines (`{"id", "kind", "text"}`, where `kind` is `section` or `query`) and reads `{"id", "vector"}` back. The results by words and by vectors are merged with reciprocal rank fusion. The operator chooses a model that covers the project's languages. Vectors are derived data under `.oxispec/cache/`, keyed by the hash of the section and the name of the model; another name means they are made again. The first vector index is a flat file searched in full; the other adapters of the design come when a project needs them.

Vectors of sections are made **only when asked for**, by `oxispec index --vectors`, which first says how many sections have none or an old one. A search makes the vector of the query and nothing else, and only in a project that has vectors; sections without a current vector are found by words. So a search never turns into a long run, and never sends a project to a service by surprise.

```yaml
# the user's own settings, such as ~/.config/oxispec/config.yaml
embedding:
  command: [oxispec-embed, ollama]   # any program that speaks the protocol; run without a shell
  model: bge-m3                      # passed to the command in OXISPEC_MODEL
```

For the common cases the repository gets **a second program, `oxispec-embed`**, written in Rust and released with oxispec: `oxispec-embed ollama` for a model served by Ollama on the same machine, and `oxispec-embed openai` for a hosted service with an OpenAI-compatible API. It needs no interpreter, and `oxispec` itself does not link its code. A key of a service is read by `oxispec-embed` from its environment; `oxispec` never reads it. The protocol stays open: a command of the operator's own, in any language, works the same way.

A **setup skill** has the agent ask whether the model is to be local or external, write the settings, try the command on one line and run the indexing. Before an external service is set up, it says that the text of the documents will be sent there and waits for a yes.

The command is **read only from the user's own settings, never from a file of the repository**, so that cloning a project and searching it cannot run a program of the project's choosing. When the command is absent or fails, search works by words and says so. A caller over MCP or HTTP never supplies a command.

The `oxispec` program makes no network call of its own: `oxispec-embed`, or the operator's command, does, and only because the operator named it. If the command or the agent is an external service, the text of the documents goes to it; the documentation and the skill say so.

### 6. Access

A limited token sees nodes of its types, as now. A section of a document that is not a node is returned only to a caller with no limit.

### 7. A stress test comes first

The test above becomes part of `oxispec-stress`, and every later step is measured with it.

| What varies | Cases |
|---|---|
| Languages | with a stemmer, in the Latin and another script; without a stemmer; written without spaces; a project with several; a document that mixes them |
| Queries | words of the text, other forms, a word inside running text, a sentence, a synonym, a typo, another language, an ID, a name from code, a title, text deep in a long document, a document that is not a node |
| Documents | 100, 1,000, 10,000 and 50,000, with some that are long and many that resemble the expected one, so that ranking is tested |
| Measures | expected section in the first five and in first place; time of the first search, of a search with nothing changed, after editing 1%, and of a query at the 95th percentile; size of the index; peak memory |

Related words and vectors are tested twice: in CI with prepared words and a stand-in command that always answers the same, which checks that the parts work together, and by hand with a real agent and real models, which shows how good the results are. The second is recorded in `docs/search.md` with the models used.

A step is accepted when no cell of the table gets worse and, at 10,000 documents, a search with nothing changed and a query at the 95th percentile each stay under one second.

## Steps

Each is its own iteration and pull request.

1. The stress test, with today's search as the baseline.
2. Partial matches, titles, names from code.
3. Sections, and documents that are not nodes.
4. Several languages.
5. Related words and the skill.
6. Vectors from a command, with `oxispec index --vectors`, `oxispec-embed` and the setup skill. Kept only if it finds what steps 2 to 5 do not.

## Consequences

- Section 9 of the design is amended: the first embedding provider is a command, not providers built into oxispec.
- Results change in shape: a hit can have no node ID, and has a section and a line. The JSON output and the MCP answer change, and a client that expects `id` on every hit has to allow for none.
- Partial matches make `no matches` rare. A caller has to read the mark to tell a weak result from a strong one.
- Related words add files to review, more with every language, and they can be wrong. They are not specifications: only search reads them.
- Vectors need a second action after documents change. Until it is taken, the changed sections are found by words only.
- `oxispec-embed` is one more program to build, release and keep working with the APIs of other projects.
- Related words and vectors depend on the agent and the model that made them, so two operators can get different results from the same documents.
- The index grows with the number of sections and languages. The times above will rise, and `docs/search.md` has to be measured again.
