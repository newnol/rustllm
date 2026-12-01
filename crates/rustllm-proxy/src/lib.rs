pub mod cache;
pub mod callbacks;
pub mod guardrails;
pub mod keys;
pub mod logs;
pub mod metrics;
pub mod persist;
pub mod routes;
pub mod ui;

pub use keys::{KeyError, KeyPatch, KeyStore, KeySpend, SpendTracker, VirtualKey};
pub use logs::{LogStore, RequestLog};
pub use metrics::MetricsStore;
pub use guardrails::check_banned_words;
pub use routes::{build_app, AppState, SharedState};

use std::{net::IpAddr, sync::Arc};

const MIN_REMOTE_MASTER_KEY_LENGTH: usize = 32;
const KNOWN_PLACEHOLDER_MASTER_KEYS: &[&str] = &[
    "sk-master",
    "sk-master-1234",
    "sk-master-change-me",
    "sk-master-test",
];

fn read_env_value(name: &str) -> Result<Option<String>, rustllm_core::LiteLLMError> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(rustllm_core::LiteLLMError::Config(
            format!("{name} must contain valid Unicode"),
        )),
    }
}

fn resolve_master_key(
    config_key: Option<String>,
    rustllm_key: Option<String>,
    litellm_key: Option<String>,
) -> Result<Option<String>, rustllm_core::LiteLLMError> {
    if let Some((name, key)) = rustllm_key
        .map(|key| ("RUSTLLM_MASTER_KEY", key))
        .or_else(|| litellm_key.map(|key| ("LITELLM_MASTER_KEY", key)))
    {
        if key.trim().is_empty() {
            return Err(rustllm_core::LiteLLMError::Config(format!(
                "{name} must not be empty"
            )));
        }
        return Ok(Some(key));
    }
    Ok(config_key)
}

/// Refuse remotely reachable startup without a non-placeholder master key.
/// Loopback remains available for local development and in-process use.
pub fn validate_master_key_for_bind(
    host: IpAddr,
    master_key: Option<&str>,
) -> Result<(), &'static str> {
    if host.is_loopback() {
        return Ok(());
    }

    let key = master_key.ok_or(
        "refusing non-loopback bind without a master key; set RUSTLLM_MASTER_KEY to a random value of at least 32 characters",
    )?;
    let key = key.trim();
    if key.len() < MIN_REMOTE_MASTER_KEY_LENGTH
        || KNOWN_PLACEHOLDER_MASTER_KEYS.contains(&key.to_ascii_lowercase().as_str())
    {
        return Err(
            "refusing non-loopback bind with a weak or placeholder master key; set RUSTLLM_MASTER_KEY to a random value of at least 32 characters",
        );
    }
    Ok(())
}

/// Load the proxy from a config file path, resolving env overrides
/// (RUSTLLM_MASTER_KEY or LITELLM_MASTER_KEY, OPENAI_API_KEY, ...).
pub fn load_state_from_file(path: &str) -> Result<Arc<AppState>, rustllm_core::LiteLLMError> {
    let raw = std::fs::read_to_string(path)?;
    load_state_from_yaml(&raw)
}

pub fn load_state_from_yaml(raw: &str) -> Result<Arc<AppState>, rustllm_core::LiteLLMError> {
    let mut cfg = rustllm_router::ProxyConfig::from_yaml_str(raw)
        .map_err(|e| rustllm_core::LiteLLMError::Config(e.to_string()))?;
    let rustllm_key = read_env_value("RUSTLLM_MASTER_KEY")?;
    let litellm_key = if rustllm_key.is_none() {
        read_env_value("LITELLM_MASTER_KEY")?
    } else {
        None
    };
    cfg.general_settings.master_key = resolve_master_key(
        cfg.general_settings.master_key.take(),
        rustllm_key,
        litellm_key,
    )?;
    let router = rustllm_router::Router::from_config(&cfg);
    let keys = keys::KeyStore::new(cfg.general_settings.master_key.clone());
    let backend = persist::backend_from_config(
        cfg.general_settings.key_store_path.as_deref(),
        cfg.general_settings.database_url.as_deref(),
    )?;
    let cache = cache::Cache::new(
        cfg.rustllm_settings.cache,
        cfg.rustllm_settings.cache_ttl_seconds,
    );
    let state = Arc::new(AppState {
        router,
        config: cfg,
        keys,
        spend: SpendTracker::new(),
        cache,
        logs: logs::LogStore::new(),
        metrics: metrics::MetricsStore::new(),
        backend,
    });
    persist::load_into(&state)?;
    Ok(state)
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn rustllm_environment_key_overrides_yaml() {
        let resolved = resolve_master_key(
            Some("yaml-key".into()),
            Some("operator-key".into()),
            Some("legacy-key".into()),
        )
        .unwrap();
        assert_eq!(resolved.as_deref(), Some("operator-key"));
    }

    #[test]
    fn legacy_environment_key_overrides_yaml() {
        let resolved = resolve_master_key(
            Some("yaml-key".into()),
            None,
            Some("legacy-key".into()),
        )
        .unwrap();
        assert_eq!(resolved.as_deref(), Some("legacy-key"));
    }

    #[test]
    fn yaml_key_remains_when_environment_is_absent() {
        let resolved = resolve_master_key(Some("yaml-key".into()), None, None).unwrap();
        assert_eq!(resolved.as_deref(), Some("yaml-key"));
    }

    #[test]
    fn empty_environment_key_is_rejected() {
        let resolved = resolve_master_key(Some("yaml-key".into()), Some("  ".into()), None);
        assert!(matches!(
            resolved,
            Err(rustllm_core::LiteLLMError::Config(_))
        ));
    }

    #[test]
    fn remote_bind_rejects_missing_and_placeholder_keys() {
        let remote = IpAddr::from([0, 0, 0, 0]);
        assert!(validate_master_key_for_bind(remote, None).is_err());
        assert!(validate_master_key_for_bind(remote, Some("sk-master-1234")).is_err());
        assert!(validate_master_key_for_bind(remote, Some("short-secret")).is_err());
        assert!(validate_master_key_for_bind(IpAddr::from([0u16; 8]), None).is_err());
    }

    #[test]
    fn remote_bind_accepts_strong_operator_key() {
        let remote = IpAddr::from([0, 0, 0, 0]);
        let key = "4c2de6a554c94ce9a8c4e66d2859ae845b507e6253874d499de448f68739dc9c";
        assert!(validate_master_key_for_bind(remote, Some(key)).is_ok());
    }

    #[test]
    fn loopback_bind_allows_local_development() {
        assert!(validate_master_key_for_bind(IpAddr::from([127, 0, 0, 1]), None).is_ok());
        assert!(validate_master_key_for_bind(IpAddr::LOCALHOST, Some("short-local-key")).is_ok());
    }
}
