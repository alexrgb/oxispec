---
id: ADR-0007
type: adr
status: proposed
date: 2026-12-05
---
# ADR-0007: Search by section, with words and vectors from the operator's tools

## Context

`oxispec search` is full-text search over nodes (BM25 with tantivy, English stemming, every word must match). A test of 34 queries over nine sample documents in English and Ukrainian found the expected document in the first five results for 17 of them.

| Kind of query | Found |
|---|---|
| Words and phrases of the text, IDs, the name of a requirement | 9 of 9 |
| English word forms | 3 of 3 |
| Names from code | 2 of 3: `refund payment` does not find `refundPayment` |
| Exact Ukrainian words, in text and in a heading | 3 of 3 |
| A question as a sentence | 0 of 3 |
| Synonyms | 0 of 4 |
| Other forms of Ukrainian words | 0 of 3 |
| A typo, a `title:` in front matter, the same meaning in other words, another language | 0 of 4 |
| A document without front matter | 0 of 2 |

Sixteen of the failed queries were then rewritten by hand with synonyms, word forms and translations joined by `OR`, as an agent could do. Thirteen found their document; the other three look for a document without front matter, which is not indexed. This is an upper bound: the words were chosen by someone who knew the texts, and nine documents say nothing about ranking in a large project.

The owner of the project asks for four things: search inside documents by section, search by meaning with vectors, a choice for whoever runs the project between a local and an external model, and a way to find documents with words of the user's language. Documentation is expected in English; another language is said in the config.

The design (section 9) already has vector search as an optional addition to BM25, with embedding providers built into oxispec.

## Options

### Where vectors come from

1. **Providers built into oxispec:** a local ONNX model and adapters for hosted services. It works out of the box, but oxispec then ships or downloads models, holds API keys, makes network calls and follows every provider's API.
2. **Only a skill for the agent.** An agent can rewrite a query and read results, but a chat agent does not produce vectors, so this alone gives no search by meaning.
3. **A command the operator configures.** oxispec sends texts to it and reads vectors back. What is behind it, a local model or a hosted service, is the operator's choice. A skill helps an agent set it up.

### Where the words of other languages come from

1. **At search time only:** the agent that searches translates and expands the query. Nothing is stored, and a person who searches without an agent gets nothing from it.
2. **Written into the project:** an agent writes related words for each section, and the index reads them. Everyone's search gains, but there is more to keep up to date and to review.

## Decision

Proposed: option 3 for vectors, and both options for words. Everything below works without a model and without a network; each layer only adds to the one before.

### 1. The unit of search is a section

Every Markdown document under `docs_dir` that `ignore:` does not leave out is indexed, node or not, one entry for each heading section. A result names the file, the headings that lead to the section, its line, and the node ID when the file is a node. A long section is split at paragraphs. Titles come from `title:` in front matter, the first heading and the names of requirements. A name from code is indexed whole and by its parts (`refundPayment`, `refund`, `payment`).

### 2. Partial matches

Results that have every word come first. When they are fewer than the limit, sections that have some of the words follow, marked as partial.

### 3. Languages

```yaml
search:
  document_language: en     # the language the documents are written in; en when absent
  query_languages: [uk]     # languages people also search in
```

The stemmer of `document_language` is used where the engine has one. It has none for Ukrainian.

### 4. Related words, written by an agent

For each section, an agent may write synonyms, related terms and, for a language without a stemmer, word forms, in the configured languages. They are kept in git under `.oxispec/search-words/`, apart from the documents, with a hash of the section they were written for. The index reads them with a lower weight than the text, and they are never shown as the text of a document.

oxispec lists the sections whose words are missing or older than the section, and takes the words back. A skill tells an agent how to write them, and how to expand a query that finds little. Which agent does it, local or hosted, is the operator's choice. Old words are still used; missing or old words never fail `check`.

### 5. Vectors, from a command

With an embedding command configured, oxispec sends it sections and queries as JSON lines (`{"id", "text"}`) and reads `{"id", "vector"}` back. BM25 and vector results are merged with reciprocal rank fusion. Vectors are derived data under `.oxispec/cache/`, keyed by the hash of the section and the name of the model; another name means they are made again. The first index is a flat file searched in full; other adapters of the design come when a project needs them.

The command is **read only from the user's own settings, never from a file of the repository**, so that cloning a project and searching it cannot run a program of the project's choosing. When the command is absent or fails, search works on words and says so. A caller over MCP or HTTP never supplies a command.

oxispec makes no network call of its own. If the command or the agent is a hosted service, the text of the documents goes to it; the documentation and the skill say so.

### 6. Access

A limited token sees nodes of its types, as now. A section of a document that is not a node is returned only to a caller with no limit.

### 7. Measure first

The sample documents and queries become a test in the repository. Each step reports what it changes there. The fifth step is kept only if it finds what the first four do not.

Steps, each its own iteration and pull request: (1) the measuring test, partial matches, titles and names from code; (2) sections and documents that are not nodes; (3) languages, related words and the skill; (4) vectors from a command.

## Consequences

- Section 9 of the design is amended: the first embedding provider is a command, not providers built into oxispec.
- Results change in shape: a hit can have no node ID and has a section and a line. The JSON output and the MCP answer change, and a client that expects `id` on every hit has to allow for none.
- Partial matches make `no matches` rare. A caller must read the mark to tell a weak result from a strong one.
- Related words add files to review and can be wrong. They are not specifications: nothing but search reads them.
- Words and vectors depend on the model that made them, so two operators can get different results from the same documents. Search by words alone stays the same for everyone.
- The index grows with the number of sections. The measurements in `docs/search.md` have to be taken again.
