//! The network connection, shared by downloads in a session. Blocking:
//! call from a background thread. Tor is not built in (PLAN.md D24): with
//! Tor on, Barley uses the Tor already running on the device (Orbot, the
//! tor service, Tor Browser) as a SOCKS proxy.

use std::sync::{Arc, Mutex};

use barley_core::Store;
use sheaf_fetch::Fetcher;

static SHARED: Mutex<Option<(Option<std::net::SocketAddr>, Arc<Fetcher>)>> = Mutex::new(None);

/// A connection set up as the user chose. Errors loudly if Tor is on but
/// not running: never falls back to a direct connection.
pub fn fetcher(store: &Store) -> Result<Arc<Fetcher>, String> {
    let opts = store.fetch_options().map_err(|e| e.to_string())?;
    let mut shared = SHARED.lock().map_err(|_| "network state poisoned".to_string())?;
    if let Some((p, f)) = shared.as_ref()
        && *p == opts.proxy
    {
        return Ok(f.clone());
    }
    let proxy = opts.proxy;
    let f = Arc::new(Fetcher::new(opts).map_err(|e| e.to_string())?);
    *shared = Some((proxy, f.clone()));
    Ok(f)
}
