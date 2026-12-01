# Configuration

`rustllm` reads a litellm-style `config.yaml`. All sections are optional; an empty file boots a proxy with no models (readiness reports `unhealthy`).

## `model_list`

Each entry creates one **deployment**. Several deployments may share a `model_name` (load balancing).

```yaml
model_list:
  - model_name: gpt-4o            # public name clients send
    rustllm_params:
      model: openai/gpt-4o        # provider/model sent upstream
      api_key_env: OPENAI_API_KEY # resolve key from this env var
      max_model_tokens: 16384     # informational
```

### `rustllm_params`

| Field | Type | Description |
|---|---|---|
| `model` | string (required) | litellm model string: `openai/gpt-4o`, `anthropic/claude-sonnet-4-5`, `gemini/gemini-2.0-flash`, or `openai/llama3@http://host:11434/v1` |
| `api_base` | string | override the provider endpoint (any OpenAI-compatible URL) |
| `api_key` | string | inline key (avoid in production) |
| `api_key_env` | string | env var name holding the key |
| *(other)* | any | forwarded to the provider as extra body fields; special keys below are consumed by the router instead |

**Router-consumed extras** (not forwarded):

| Key | Effect |
|---|---|
| `weight` | routing weight (weighted sampling; default 1) |
| `azure_deployment_name` | Azure deployment name (with the `azure/` model tag) |
| `api_version` | Azure API version (default `2024-02-01`) |
| `api_base` | alternative place to set the endpoint |

**Azure example**:

```yaml
model_list:
  - model_name: gpt-4o
    rustllm_params:
      model: azure/gpt-4o
      api_base: https://myresource.openai.azure.com
      api_key_env: AZURE_API_KEY
      azure_deployment_name: my-gpt4o-deployment
      api_version: 2024-06-01
```

Key resolution order: `api_key` → `api_key_env` → first non-empty of `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, `AZURE_API_KEY`.

### Model string grammar

```
[provider-tag/]model-name[@api-base]
```

- no tag → `openai` semantics
- `anthropic`/`claude`, `gemini`, `openai`/`azure`/anything-OpenAI-compatible
- `@base` embeds an api_base inline (e.g. `openai/llama3@http://localhost:11434/v1`)

## `rustllm_settings`

```yaml
rustllm_settings:
  num_retries: 2              # attempts per deployment (0 = single try)
  request_timeout_ms: 60000   # per-attempt timeout
  drop_params: true           # accepted, informational
  banned_words:               # guardrail: reject requests containing these
    - "internal-project-name"
  cache: true                 # response cache for identical non-stream chats
  cache_ttl_seconds: 600      # default 600
  callbacks:                  # webhooks POSTed on every completed request
    - "https://obs.example.com/hook"
  global_max_budget: 100.0    # proxy-wide spend ceiling (USD)
  global_max_requests_per_minute: 600
```

### Budget windows

Virtual keys accept a `budget_duration` (`"1d"`, `"12h"`, `"30m"`, `"45s"`)
via `/key/generate` or `/key/update`. When the window elapses the key's spend
resets to zero, matching litellm's budget_duration feature:

```json
POST /key/generate
{"key_alias": "team-a", "max_budget": 10.0, "budget_duration": "1d"}
```

### mock_response

Any deployment can serve canned responses without network access (litellm's
`mock_response`), useful for tests and demos:

```yaml
model_list:
  - model_name: fake-model
    rustllm_params:
      model: openai/fake-model
      mock_response: "This is a canned reply."
```

## `router_settings`

```yaml
router_settings:
  fallbacks:                   # try these model_names when the primary fails
    - gpt-4o: [claude-sonnet, local-ollama]
  allowed_fails: 3             # consecutive fails before cooldown
  cooldown_time_seconds: 60    # deployment cooldown after allowed_fails
  routing_strategy: simple-shuffle  # or: latency-based
```

`routing_strategy`:
- `simple-shuffle` — random pick among healthy deployments, weighted by `weight`
- `latency-based` — lowest EWMA latency first (0.7·old + 0.3·sample on each success); untried deployments are probed first so every deployment gets measured before ranking kicks in

## `general_settings`

```yaml
general_settings:
  key_store_path: ./keys.json # persist virtual keys + spend across restarts
  database_url: ""             # accepted, not yet used
```

`key_store_path` writes an atomic JSON snapshot on every key mutation and
spend record, and loads it at boot. Corrupt or future-version files fail
startup with a config error. RPM windows reset on load (they are rolling
counters).

`database_url: sqlite:path/to.db` switches persistence to a SQLite backend
(bundled rusqlite, transactional saves). sqlite wins when both are set;
other database_url schemes are accepted but ignored (warned) until a
Postgres backend lands.

## Environment overrides

| Variable | Overrides |
|---|---|
| `RUSTLLM_MASTER_KEY` | `general_settings.master_key` (preferred) |
| `LITELLM_MASTER_KEY` | `general_settings.master_key` when `RUSTLLM_MASTER_KEY` is unset |
| `OPENAI_BASE_URL` | default OpenAI api_base |

Non-loopback binds require a non-placeholder master key of at least 32
characters. Generate a random value instead of committing one to YAML.
