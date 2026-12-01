# Getting Started

## Prerequisites

- Rust 1.80+ (`rustup default stable`)
- No system OpenSSL required (the stack uses rustls)

## Build & Test

```bash
git clone https://github.com/bthomeparsec-ux/rustllm
cd rustllm
cargo build --release
cargo test        # full suite, offline (mock upstreams on loopback)
```

## Configure

Create `config.yaml` (see [configuration.md](configuration.md)):

```yaml
model_list:
  - model_name: gpt-4o
    rustllm_params:
      model: openai/gpt-4o
      api_key_env: OPENAI_API_KEY
  - model_name: claude-sonnet
    rustllm_params:
      model: anthropic/claude-sonnet-4-5
      api_key_env: ANTHROPIC_API_KEY

router_settings:
  fallbacks:
    - gpt-4o: [claude-sonnet]
```

## Run

```bash
export OPENAI_API_KEY=sk-...
export RUSTLLM_MASTER_KEY="$(openssl rand -hex 32)"
cargo run --release -p server -- --config config.yaml --port 4000
```

The server binds `127.0.0.1:4000` by default. Use `--host 0.0.0.0` to expose it (mind your firewall).

## First request

```bash
curl http://127.0.0.1:4000/v1/chat/completions \
  -H "Authorization: Bearer $RUSTLLM_MASTER_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt-4o",
    "messages": [{"role": "user", "content": "hello"}]
  }'
```

Streaming:

```bash
curl -N http://127.0.0.1:4000/v1/chat/completions \
  -H "Authorization: Bearer $RUSTLLM_MASTER_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model": "gpt-4o", "stream": true, "messages": [{"role": "user", "content": "hello"}]}'
```

## Generate a virtual key (master only)

```bash
curl -X POST http://127.0.0.1:4000/key/generate \
  -H "Authorization: Bearer $RUSTLLM_MASTER_KEY" \
  -H "Content-Type: application/json" \
  -d '{"key_alias": "team-a", "max_budget": 5.0, "models": ["gpt-4o"], "rpm_limit": 60}'
```

Use the returned `sk-...` key like a normal API key; it is now scoped to `gpt-4o`, capped at $5 and 60 requests/minute.

## Environment variables

| Variable | Purpose |
|---|---|
| `RUSTLLM_MASTER_KEY` | master key; overrides config (preferred) |
| `LITELLM_MASTER_KEY` | legacy master key when `RUSTLLM_MASTER_KEY` is unset |
| `LITELLM_CONFIG_FILE_PATH` | config path when `--config` absent |
| `LITELLM_PORT` / `LITELLM_HOST` | bind address fallbacks |
| `OPENAI_API_KEY` / `ANTHROPIC_API_KEY` / `GEMINI_API_KEY` | provider credentials |
| `OPENAI_BASE_URL` | default base URL for the `openai/` provider tag |
| `RUST_LOG` | tracing filter (e.g. `debug,rustllm_router=trace`) |
