---
name: oxispec-setup-vectors
description: "Set up search by meaning: choose a local or external embedding model, write the person's own settings, and make the vectors with oxispec index --vectors. Use when asked to set up vector or semantic search, or when search misses sections that mean the same as the question."
metadata:
  generated-by: oxispec
  content-hash: "571ee90d8d6a343b"
---

# Set up search by meaning

Search by words finds what a document says. Vectors let it also find a section by what it means, in any language the model covers. They are optional and are made only when someone asks for them. This skill sets them up for one person, on one machine.

## Before anything is sent

Ask the person two things, and do nothing until they answer:

1. **Local or external?** A model on this machine (Ollama) sends nothing out. An external service receives **the text of the documents** and of every query. Say that, in those words, and wait for a clear yes before you set up an external service.
2. **Which model?** It has to cover the languages of the project (`search.document_languages` and `search.query_languages` in `.oxispec/config.yaml`). A multilingual model such as `bge-m3` does; an English-only one does not find a Japanese section from an English query.

## Steps

1. For a local model, check that Ollama runs and has the model: `ollama list`. If it does not have it, say which command pulls it (`ollama pull bge-m3`) and let the person run it.
2. Write the settings in the person's **own** file, not in the project: `~/.config/oxispec/config.yaml` (`%APPDATA%\oxispec\config.yaml` on Windows). Keep any other settings in it.

   ```yaml
   embedding:
     command: [oxispec-embed, ollama]
     model: bge-m3
   ```

   For an external service that speaks OpenAI's API, use `command: [oxispec-embed, openai]` and its model name (`text-embedding-3-small`). The person puts `OPENAI_API_KEY` in the environment oxispec runs in (and `OPENAI_BASE_URL` for a service other than OpenAI); you do not.

   `command` is a program and its arguments, run without a shell. `oxispec-embed` comes with oxispec; any program that reads `{"id", "kind", "text"}` lines and writes `{"id", "vector"}` lines works. Never put the command in the project's config: it is not read there, so that a repository cannot make oxispec run a program.
3. Try it on what the project has: `oxispec index --vectors --dry-run` says how many sections would be sent and how many characters, and sends none.
4. Run `oxispec index --vectors`. It makes the vectors in batches and keeps them as it goes, so it can be stopped and run again. It makes only what is missing or changed.
5. Check that it works: `oxispec search "<a question in other words>"`. A section found only by its meaning is marked `[similar]`. If unrelated sections show up, ask the person to set `min_similarity` under `embedding:` to a cosine below which a section found only by its vector is left out; models differ, so measure with a few questions before choosing.

## Rules

- Never ask for, print or write an API key. A service's key is read by `oxispec-embed` from its own environment, and the person sets it.
- Never run `oxispec index --vectors` for an external service before the person said yes to sending the text.
- A search never makes vectors of the documents. After the documents change, `oxispec index --vectors` makes the new ones.
