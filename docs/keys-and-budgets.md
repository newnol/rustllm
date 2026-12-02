# Keys & Budgets

## Key hierarchy

| Key | Powers |
|---|---|
| **Master key** (`RUSTLLM_MASTER_KEY`, legacy `LITELLM_MASTER_KEY`, or `general_settings.master_key`) | full access + key management endpoints (`/key/generate`, `/key/info`, `/key/block`, `/global/spend`) |
| **Virtual key** (generated via `/key/generate`) | model inference only, scoped by allowlist, budget and RPM limit |

Virtual keys are random `sk-<24 hex>` values held in the in-memory `KeyStore`.

## Virtual key fields

| Field | Effect |
|---|---|
| `key_alias` | display name in `/key/info` |
| `max_budget` | USD spend ceiling; checked **before** each request against spend so far (429 when exceeded) |
| `models` | allowlist; empty/absent = all models (403 for out-of-scope models) |
| `rpm_limit` | max requests per rolling 60s window (429 when exceeded) |
| `blocked` | instant 401 for all requests |
| `expires_at` | unix-seconds expiry; 401 after |
| `max_parallel_requests` | in-flight request ceiling per key; over-limit concurrent requests get 429; slots release on completion |

## Spend tracking

`SpendTracker` accumulates per key: `total_spend`, `total_tokens`, `total_requests`, plus a rolling 60-second request counter for RPM. Cost per request is computed from the pricing catalog (see [router.md](router.md)).

- Non-streaming: cost is known from the response `usage`.
- Streaming: usage is taken from the provider's terminal usage event (OpenAI `include_usage` chunk, Anthropic `message_stop`, Gemini accumulated `usageMetadata`) and recorded when the stream completes.

## Request-time checks (in order)

1. key present & valid (master/virtual/blocked/expired) → 401
2. model allowlist → 403
3. RPM limit → 429
4. budget (spend so far vs `max_budget`) → 429
5. model configured → 404
6. inference → upstream errors surface with upstream status

## Teams

Keys may carry a `team_id` (set at generate time or via `/key/update`).
`GET /team/spend` (master) aggregates spend, requests, tokens and budget
per team. Team assignment does not change request permissions — it is a
reporting/budgeting grouping, like litellm teams.

## Updating keys

`POST /key/update` (master) patches any subset of the fields above on an
existing key (404 for unknown keys). `/key/generate` additionally accepts
`expires_at` and `max_parallel_requests`.

## Persistence

Set `general_settings.key_store_path` to a file path: an atomic JSON
snapshot of all virtual keys and spend counters is written on every key
mutation and spend record, and restored at boot. RPM windows and in-flight
counters reset on load (rolling runtime state). Without the setting,
state is in-memory and restarts reset keys and spend; the stores are
isolated in `rustllm-proxy::keys`/`rustllm-proxy::persist` so a
Postgres/SQLite backend can replace them without touching route handlers.
