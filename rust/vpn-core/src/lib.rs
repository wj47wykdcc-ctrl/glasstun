pub mod config;
pub mod crypto;
mod ffi;
pub mod protocols;
pub mod http_proxy;

use config::StartConfig;
use parking_lot::Mutex;
use http_proxy::HttpProxyServer;
use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static STATE: Mutex<Option<HttpProxyServer>> = Mutex::new(None);

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            // Two worker threads is plenty for a per-device proxy relay and
            // keeps the Network Extension's tight memory budget intact.
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to build tokio runtime")
    })
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("already running")]
    AlreadyRunning,
    #[error("not running")]
    NotRunning,
    #[error("bad config: {0}")]
    BadConfig(#[from] serde_json::Error),
    #[error(transparent)]
    Outbound(#[from] protocols::OutboundError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub fn start(config_json: &str) -> Result<u16, CoreError> {
    let mut guard = STATE.lock();
    if guard.is_some() {
        return Err(CoreError::AlreadyRunning);
    }
    let cfg: StartConfig = serde_json::from_str(config_json)?;
    let outbound = config::build_outbound(&cfg.outbound)?;

    let server = runtime().block_on(HttpProxyServer::start(cfg.local_port, outbound))?;
    let port = server.local_addr.port();
    *guard = Some(server);
    Ok(port)
}

pub fn stop() -> Result<(), CoreError> {
    let mut guard = STATE.lock();
    match guard.take() {
        Some(server) => {
            server.stop();
            Ok(())
        }
        None => Err(CoreError::NotRunning),
    }
}

pub fn stats_json() -> String {
    use std::sync::atomic::Ordering;
    let guard = STATE.lock();
    match guard.as_ref() {
        Some(s) => serde_json::json!({
            "running": true,
            "local_port": s.local_addr.port(),
            "bytes_up": s.bytes_up.load(Ordering::Relaxed),
            "bytes_down": s.bytes_down.load(Ordering::Relaxed),
        })
        .to_string(),
        None => serde_json::json!({ "running": false }).to_string(),
    }
}
