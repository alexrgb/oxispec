# oxispec-embed

The program `oxispec index --vectors` runs to make vectors. It reads one JSON line `{"id", "kind", "text"}` for each text from its input, asks a model, and writes one line `{"id", "vector"}` for each. `oxispec` itself never talks to a model or a service.

```yaml
# your own settings, such as ~/.config/oxispec/config.yaml
embedding:
  command: [oxispec-embed, ollama]
  model: bge-m3
```

- `oxispec-embed ollama` asks a model served by [Ollama](https://ollama.com) (`OLLAMA_HOST`, default `http://localhost:11434`). The model is `OXISPEC_MODEL`, which oxispec sets from `embedding.model`.
- `oxispec-embed openai` asks OpenAI's `/embeddings` API, or any service that speaks it (`OPENAI_BASE_URL`, default `https://api.openai.com/v1`). The key is `OPENAI_API_KEY`, read from the environment of the command and never from a settings file.

Both speak http and https (rustls, with the web's root certificates built in).

Any other program that speaks the same lines works in its place, in any language. See the OxiSpec documentation, `docs/search.md`.
