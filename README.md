# rustllm

A Rust rewrite of the core of [BerriAI/litellm](https://github.com/BerriAI/litellm): an OpenAI-compatible LLM gateway with a provider SDK, intelligent routing, and virtual-key budget management. Fast startup, single static binary, no Python runtime.

## Quick start

```bash
cargo build --release
export OPENAI_API_KEY=sk-...
export RUSTLLM_MASTER_KEY="$(openssl rand -hex 32)"
cargo run --release -p server -- --config config.yaml --port 4000

curl http://127.0.0.1:4000/v1/chat/completions \
  -H "Authorization: Bearer $RUSTLLM_MASTER_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model": "gpt-4o", "messages": [{"role": "user", "content": "hello"}]}'
```

## Features

- **OpenAI-compatible API**: `/v1/chat/completions` (streaming SSE + non-streaming), `/v1/embeddings`, `/v1/models`, `/health/*`
- **Providers**: OpenAI + any OpenAI-compatible base (vLLM, Ollama, Mistral, DeepSeek, Groq, Together, ...), Azure OpenAI, Anthropic (full tool-call translation), Gemini, Cohere v2, AWS Bedrock Converse (from-scratch SigV4, verified against official AWS vectors)
- **Routing**: multiple deployments per model, weighted `simple-shuffle` or `latency-based` (EWMA) strategies, fallbacks, retries, timeouts, per-deployment cooldowns
- **Virtual keys**: model allowlists, USD budgets, RPM limits, per-key parallel-request limits, expiry, spend tracking, update/block, teams (`team_id` + `/team/spend`), optional persistence (atomic JSON or SQLite) across restarts
- **Guardrails**: config-driven `banned_words` request blocking
- **Admin API** (master key): `/key/generate|info|update|block`, `/model/info|new|delete`, `/global/spend`, `/spend/logs`
- **Observability**: Prometheus `/metrics` (requests, tokens, spend by model)
- **Legacy**: `/v1/completions` text-completion passthrough
- **Observability**: Prometheus `/metrics` (requests, tokens, spend by model)
- **Legacy**: `/v1/completions` text-completion passthrough
- **Pricing**: the full litellm `model_prices_and_context_window.json` catalog embedded — per-request cost accounting and request logs
- **Offline test suite**: 129 tests including 16 end-to-end tests against in-process mock upstreams

## Documentation

- [Getting started](docs/getting-started.md)
- [Architecture](docs/architecture.md)
- [Configuration](docs/configuration.md)
- [API reference](docs/api-reference.md)
- [Providers](docs/providers.md)
- [Router](docs/router.md)
- [Keys & budgets](docs/keys-and-budgets.md)
- [Testing strategy](docs/testing.md)
- [Admin dashboard](docs/ui.md)
- [Docker & GHCR deployment](docs/docker.md)
- [Benchmarks vs litellm](docs/benchmarks.md) (~86x throughput, ~119x p50 latency, 71x faster cold start, 140x less memory)
- [Codebase graph & coverage](docs/codebase-graph.md)
- [Roadmap (part-by-part plan)](docs/roadmap.md)

## Layout

```
crates/
├── rustllm-core       # types, errors, pricing catalog
├── rustllm-providers  # OpenAI/Azure, Anthropic, Gemini adapters + SSE
├── rustllm-router     # config.yaml, deployments, fallbacks, cooldowns
├── rustllm-proxy      # axum server: auth, budgets, spend, endpoints
└── server             # rustllm-proxy binary
```

## License

MIT, same as litellm.
