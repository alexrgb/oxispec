---
name: oxispec-write-search-words
description: "Write related words for search: translations, synonyms and word forms for the sections of the documents, in each language the project searches in, and ask again with other words when a search finds little. Use when search misses a section because it is worded differently or written in another language."
metadata:
  generated-by: oxispec
  content-hash: "3b35ecf6132a0523"
---

# Write related words for search

Search finds the words a document says. Related words let it also find a section by a translation, a synonym or another form of a word that the section does not say. The words are kept in `.oxispec/search-words/`, next to the project and not inside the documents.

## Steps

1. List what is missing: `oxispec search-words list --limit 20`. Each entry is a section, the language to write in, the language the section is in, and a `hash`. Narrow with `--language de`. The first line counts what is missing and old over all sections; do not try to do all of them in one go.
2. For each section write a few words in the language asked for: a translation when it differs from the language of the section, otherwise synonyms, terms people use for the same thing, and forms of the words that a stemmer would not reduce (in a language the engine has no stemmer for, the forms people write).
3. Keep the words in a file of JSON, one object for each section and language, with the `path`, `language`, `section`, `part` and `hash` exactly as listed: `[{"path": "docs/a.md", "language": "en", "section": "Cache > Decision", "part": 0, "hash": "…", "words": ["refund", "money back"]}]`. Then `oxispec search-words add words.json`. A call that names a section that changed since it was listed, or a language the project does not list, keeps nothing and says why; list again.
4. To redo old words, list them with `oxispec search-words list --state old`.

## Making a query that finds little find more

When `oxispec search "<words>"` finds nothing, or only partial results, ask again before giving up: with the words in another language of the project (`search.query_languages` and `search.document_languages` in the config), with a synonym, with the singular, and with one word of the question instead of all of them. Do not write related words for a query; write them for sections.

## Rules

- Words are short: one to three words each, at most 40 for a section, written as people would type them. Not sentences, not text copied from the section, not IDs.
- Write only for the sections you were asked for, and read each section before you write. A wrong translation misleads the search of everyone.
- Never change a document to add words to it.
- Old words still count in a search, so listing a section as `old` is a request to check them, not a failure.
