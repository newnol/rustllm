use rustllm_proxy::{build_app, validate_master_key_for_bind};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let config_path = args
        .iter()
        .position(|a| a == "--config" || a == "-c")
        .and_then(|i| args.get(i + 1))
        .cloned()
                .or_else(|| std::env::var("RUSTLLM_CONFIG_FILE_PATH").ok())
        .or_else(|| std::env::var("LITELLM_CONFIG_FILE_PATH").ok())
        .unwrap_or_else(|| "config.yaml".to_string());

    let port: u16 = args
        .iter()
        .position(|a| a == "--port" || a == "-p")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
                .or_else(|| std::env::var("RUSTLLM_PORT").ok().and_then(|p| p.parse().ok()))
        .or_else(|| std::env::var("LITELLM_PORT").ok().and_then(|p| p.parse().ok()))
        .unwrap_or(4000);

    let host: std::net::IpAddr = args
        .iter()
        .position(|a| a == "--host")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
                .or_else(|| std::env::var("RUSTLLM_HOST").ok().and_then(|h| h.parse().ok()))
        .or_else(|| std::env::var("LITELLM_HOST").ok().and_then(|h| h.parse().ok()))
        .unwrap_or(std::net::IpAddr::from([127, 0, 0, 1]));

    let state = match rustllm_proxy::load_state_from_file(&config_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to load config `{config_path}`: {e}");
            eprintln!("usage: rustllm-proxy --config config.yaml --port 4000");
            std::process::exit(1);
        }
    };

    if let Err(message) =
        validate_master_key_for_bind(host, state.keys.master_key().map(String::as_str))
    {
        eprintln!("{message}");
        std::process::exit(1);
    }

    let models = state.router.model_names();
    tracing::info!(
        models = ?models,
        master_key_set = state.keys.master_key().is_some(),
        "rustllm proxy starting"
    );

    let addr = SocketAddr::new(host, port);
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("cannot bind {addr}: {e}"));
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let ctrl_c = async {
                tokio::signal::ctrl_c()
                    .await
                    .expect("failed to install SIGINT handler");
            };
            #[cfg(unix)]
            let terminate = async {
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("failed to install SIGTERM handler")
                    .recv()
                    .await;
            };
            #[cfg(not(unix))]
            let terminate = std::future::pending::<()>();
            tokio::select! {
                _ = ctrl_c => tracing::info!("SIGINT received, shutting down"),
                _ = terminate => tracing::info!("SIGTERM received, shutting down"),
            }
        })
        .await
        .unwrap();
}
