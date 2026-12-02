# Docker

rustllm ships as a single static-ish binary, so the image is minimal:
a multi-stage build compiles the workspace with a Rust builder, then copies
only the ~10 MB proxy binary into a `debian:bookworm-slim` runtime running
as an unprivileged user.

- Dockerfile: multi-stage, cache mounts for repeat builds
- Registry: **`ghcr.io/bthomeparsec-ux/rustllm`**
- CI: `.github/workflows/docker.yml` builds, pushes and smoke-tests the
  image on every push to `main` (and `v*` tags); PRs build without pushing

## Quick start

```bash
export RUSTLLM_MASTER_KEY="$(openssl rand -hex 32)"
docker run -d --name rustllm \
  -p 4000:4000 \
  -e RUSTLLM_MASTER_KEY \
  -v $(pwd)/config.yaml:/app/config.yaml:ro \
  ghcr.io/bthomeparsec-ux/rustllm:latest
```

Then:

```bash
curl http://localhost:4000/health/readiness
curl -H "Authorization: Bearer $RUSTLLM_MASTER_KEY" http://localhost:4000/v1/models
# admin dashboard
open http://localhost:4000/ui
```

## docker compose

A ready `docker-compose.yml` sits in the repo root:

```bash
export RUSTLLM_MASTER_KEY="$(openssl rand -hex 32)"
export OPENAI_API_KEY=sk-...
docker compose up -d
```

It mounts your `config.yaml`, passes provider keys via environment, and
persists virtual keys/spend in the `rustllm-data` volume.

## Build locally

```bash
docker build -t rustllm:local .
export RUSTLLM_MASTER_KEY="$(openssl rand -hex 32)"
docker run --rm -p 4000:4000 -e RUSTLLM_MASTER_KEY \
  -v $(pwd)/config.yaml:/app/config.yaml:ro rustllm:local
```

The build needs no Node — the dashboard's TypeScript bundle is committed at
`crates/rustllm-proxy/src/ui-assets/`.

## Configuration

| Env | Meaning | Default |
|---|---|---|
| `RUSTLLM_MASTER_KEY` | master key; overrides config and is required for remote binds | – |
| `RUSTLLM_CONFIG_FILE_PATH` | config file path | `/app/config.yaml` |
| `RUSTLLM_HOST` / `RUSTLLM_PORT` | bind address | `0.0.0.0` / `4000` |
| `OPENAI_API_KEY` etc. | provider keys resolved by `api_key_env` | – |

Legacy `LITELLM_*` env names and `litellm_settings`/`litellm_params` config
keys still work (aliases), so existing litellm deployments can switch by
changing only the image.

## Image tags

| Tag | Meaning |
|---|---|
| `latest` | last build of `main` |
| `main` | branch build |
| `v1.2.3` | tag builds (`v*`) |
| `sha-<commit>` | exact commit |

## Persistence

Set `general_settings.key_store_path` (e.g. `/app/data/keys.json`) and mount
a volume at `/app/data` to keep virtual keys and spend across restarts. The
key store file is created with mode `0600`.
