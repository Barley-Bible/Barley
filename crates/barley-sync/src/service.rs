//! The sync service: an iroh endpoint on its own thread that pairs devices
//! and exchanges bundles with the group.
//!
//! The app gives it the latest data to share ([`Sync::set_local`]) and
//! takes what other devices sent ([`Sync::take_received`]) to merge itself,
//! so only the app writes the user's files.
//!
//! - **Same network:** devices are found by mDNS or at the addresses they
//!   last reported; with the relay off nothing leaves the network.
//! - **Other networks (opt-in):** the public iroh relays or the user's own
//!   ([`Relay`]). Devices tell each other their relay when they pair and
//!   sync, so nothing is published to any lookup service.
//! - **Protocols:** `barley/pair/1` (a joining device shows an invitation's
//!   token and receives the group key) and `barley/sync/1` (both devices
//!   send what they know about the group and their sealed bundle). A sync
//!   connection from a device that isn't in the group is closed at once.
//! - `barley/ask/1`: a request to another device of the group and its
//!   replies, streamed (a phone asking its paired computer's model, D36).
//!   What the request means is the app's ([`Responder`], [`Requester`]);
//!   the connection is end-to-end encrypted and only members are answered.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMap, RelayMode, RelayUrl, TransportAddr};
use iroh_mdns_address_lookup::MdnsAddressLookup;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::bundle::{self, GroupKey, MAX_BUNDLE};
use crate::folder::{self, DropBox, FsFolder};
use crate::invite::{Invitation, VALID_SECS};
use crate::state::{Device, Group, Relay, Removed, State, now};
use crate::{Error, Result};

const ALPN_SYNC: &[u8] = b"barley/sync/1";
const ALPN_PAIR: &[u8] = b"barley/pair/1";
const ALPN_ASK: &[u8] = b"barley/ask/1";
/// The most a request may hold (a prompt with its sources is tens of
/// kilobytes), and a reply frame.
const MAX_REQUEST: usize = 4 << 20;
const MAX_REPLY: usize = 1 << 20;
/// While a request is being worked on with nothing to send, an empty frame
/// this often says it still is (so the asker can stop, or see it has gone).
const STILL_WORKING: Duration = Duration::from_secs(2);
/// An asker gives up on a device that has said nothing for this long.
const SILENT_FOR: Duration = Duration::from_secs(60);
/// The close code for "this device takes no requests".
const NOT_OFFERED: u32 = 2;
/// How often the group is synced when nothing asks sooner.
const PERIOD: Duration = Duration::from_secs(180);
const DIAL_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_HEADER: usize = 1 << 20;
/// How often the sync folder is checked for other devices' files.
const FOLDER_PERIOD: Duration = Duration::from_secs(20);

/// Data another device sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    pub from: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceStatus {
    pub id: String,
    pub name: String,
    /// When this device last synced with it (Unix seconds).
    pub last_sync: Option<u64>,
    /// Whether the last try reached it.
    pub reached: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inviting {
    pub text: String,
    pub expires: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub name: String,
    /// How other networks are reached, and the relay connected to now.
    pub relay_setting: Relay,
    pub relay: Option<String>,
    /// Keep syncing after the app's window closes (desktop).
    pub background: bool,
    /// The sync folder, and when it last worked (Unix seconds) or why not.
    pub folder: Option<String>,
    pub folder_result: Option<std::result::Result<u64, String>>,
    pub paired: bool,
    pub devices: Vec<DeviceStatus>,
    pub inviting: Option<Inviting>,
    pub joining: bool,
    pub syncing: bool,
    /// The outcome of the last pairing or sync worth telling the user.
    pub message: Option<std::result::Result<String, String>>,
}

#[derive(Default)]
struct Live {
    inviting: Option<(Invitation, u64)>,
    joining: bool,
    syncing: bool,
    message: Option<std::result::Result<String, String>>,
    reached: HashMap<String, bool>,
    /// A hash of the last data received from each device, so the same data
    /// isn't handed over twice.
    seen: HashMap<String, u64>,
    /// The sync folder: the change stamp of each file last read, a hash of
    /// what this device last wrote there, and how the last check went.
    folder_stamps: HashMap<String, u64>,
    folder_written: Option<u64>,
    folder_result: Option<std::result::Result<u64, String>>,
}

struct Shared {
    state: Mutex<State>,
    live: Mutex<Live>,
    local: Mutex<Option<Vec<u8>>>,
    inbox: Mutex<Vec<Received>>,
    wake: Notify,
    stop: Notify,
    opts: Options,
}

/// Opens the folder named in the settings (Android reaches folders through
/// the system's document access; elsewhere a path is opened directly).
pub type FolderOpener = Arc<dyn Fn(&str) -> Result<Box<dyn DropBox>> + Send + std::marker::Sync>;

/// Answers another device's request: called on a thread of its own with the
/// asking device's name, the request, and a function that sends a reply
/// frame (it returns false once the asker has gone or stopped; stop then).
/// Only devices in the group reach it.
pub type Responder = Arc<dyn Fn(&str, &[u8], &mut dyn FnMut(&[u8]) -> bool) + Send + std::marker::Sync>;

/// Choices for starting the service.
#[derive(Clone)]
pub struct Options {
    /// Find devices on the network by mDNS (tests turn it off to prove a
    /// path through the relay).
    pub mdns: bool,
    /// Sync with devices directly, both ways (tests turn it off to prove the
    /// folder).
    pub direct: bool,
    /// How to open the sync folder; None opens it as a path.
    pub open_folder: Option<FolderOpener>,
    /// Answers the group's other devices' requests; None takes none.
    pub responder: Option<Responder>,
}

impl Default for Options {
    fn default() -> Self {
        Options { mdns: true, direct: true, open_folder: None, responder: None }
    }
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options").field("mdns", &self.mdns).field("direct", &self.direct).field("open_folder", &self.open_folder.is_some()).field("responder", &self.responder.is_some()).finish()
    }
}

/// A running sync service. Dropping it stops it.
pub struct Sync {
    shared: Arc<Shared>,
    rt: tokio::runtime::Handle,
    ep: Endpoint,
}

impl Sync {
    /// Start the service with the state in `path` (made if missing) and this
    /// device's name.
    pub fn start(path: &Path, name: &str) -> Result<Sync> {
        Sync::start_with(path, name, Options::default())
    }

    pub fn start_with(path: &Path, name: &str, opts: Options) -> Result<Sync> {
        let mut state = State::load(path, name)?;
        if state.name != name && !name.is_empty() {
            state.name = name.into();
        }
        let shared = Arc::new(Shared { state: Mutex::new(state), live: Mutex::default(), local: Mutex::new(None), inbox: Mutex::new(vec![]), wake: Notify::new(), stop: Notify::new(), opts: opts.clone() });
        let (tx, rx) = std::sync::mpsc::channel();
        let sh = shared.clone();
        std::thread::Builder::new()
            .name("barley-sync".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = tx.send(Err(Error::Net(e.to_string())));
                        return;
                    }
                };
                rt.block_on(async move {
                    let ep = match bind(&sh, sh.opts.mdns).await {
                        Ok(ep) => ep,
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            return;
                        }
                    };
                    let _ = tx.send(Ok((tokio::runtime::Handle::current(), ep.clone())));
                    tokio::spawn(accept_loop(ep.clone(), sh.clone()));
                    let mut direct_tick = tokio::time::interval(PERIOD);
                    let mut folder_tick = tokio::time::interval(FOLDER_PERIOD);
                    // the first ticks are immediate; the app asks for a sync at start itself
                    direct_tick.tick().await;
                    folder_tick.tick().await;
                    loop {
                        tokio::select! {
                            _ = sh.stop.notified() => break,
                            _ = sh.wake.notified() => sync_all(&ep, &sh).await,
                            _ = direct_tick.tick() => sync_all(&ep, &sh).await,
                            _ = folder_tick.tick() => folder_round(&ep, &sh).await,
                        }
                    }
                    ep.close().await;
                });
            })
            .map_err(Error::Io)?;
        let (rt, ep) = rx.recv().map_err(|_| Error::Net("the sync service failed to start".into()))??;
        Ok(Sync { shared, rt, ep })
    }

    pub fn status(&self) -> Status {
        let st = self.shared.state.lock().unwrap();
        let live = self.shared.live.lock().unwrap();
        let t = now();
        Status {
            name: st.name.clone(),
            relay_setting: st.relay.clone(),
            relay: my_relay(&self.ep),
            background: st.background,
            folder: st.folder.clone(),
            folder_result: live.folder_result.clone(),
            paired: st.group.is_some(),
            devices: st
                .group
                .iter()
                .flat_map(|g| g.devices.iter())
                .map(|d| DeviceStatus { id: d.id.clone(), name: d.name.clone(), last_sync: d.last_sync, reached: live.reached.get(&d.id).copied() })
                .collect(),
            inviting: live.inviting.as_ref().filter(|(_, e)| *e > t).map(|(i, e)| Inviting { text: i.to_text(), expires: *e }),
            joining: live.joining,
            syncing: live.syncing,
            message: live.message.clone(),
        }
    }

    /// The data this device shares from now on.
    pub fn set_local(&self, plain: Vec<u8>) {
        *self.shared.local.lock().unwrap() = Some(plain);
    }

    /// What asks the group's other devices.
    pub fn requester(&self) -> Requester {
        Requester { shared: self.shared.clone(), rt: self.rt.clone(), ep: self.ep.clone() }
    }

    /// Data received since the last call, oldest first.
    pub fn take_received(&self) -> Vec<Received> {
        std::mem::take(&mut *self.shared.inbox.lock().unwrap())
    }

    /// Sync with every device in the group now.
    pub fn sync_now(&self) {
        self.shared.wake.notify_one();
    }

    /// Start a group if there is none and return an invitation (as text,
    /// for a QR code) valid for ten minutes.
    pub fn invite(&self) -> Result<String> {
        {
            let mut st = self.shared.state.lock().unwrap();
            if st.group.is_none() {
                st.group = Some(Group { key: GroupKey::generate()?, devices: vec![], removed: vec![] });
            }
            st.port = st.port.or(my_port(&self.ep));
            st.save()?;
        }
        let mut token = [0u8; 32];
        getrandom::fill(&mut token).map_err(|e| Error::Random(e.to_string()))?;
        let inv = Invitation { inviter: self.ep.id(), name: self.shared.state.lock().unwrap().name.clone(), addrs: my_addrs(&self.ep), relay: my_relay(&self.ep), token };
        let text = inv.to_text();
        let mut live = self.shared.live.lock().unwrap();
        live.inviting = Some((inv, now() + VALID_SECS));
        live.message = None;
        Ok(text)
    }

    pub fn cancel_invite(&self) {
        self.shared.live.lock().unwrap().inviting = None;
    }

    /// Join the group of the device that made this invitation. Returns at
    /// once; [`status`](Self::status) tells how it went.
    pub fn join(&self, text: &str) -> Result<()> {
        let inv = Invitation::parse(text)?;
        if self.shared.state.lock().unwrap().group.is_some() {
            return Err(Error::Invalid("this device already syncs with a group; stop syncing here first".into()));
        }
        if inv.inviter == self.ep.id() {
            return Err(Error::Invalid("that invitation is from this device; open it on the other device".into()));
        }
        {
            let mut live = self.shared.live.lock().unwrap();
            live.joining = true;
            live.message = None;
        }
        let (ep, sh) = (self.ep.clone(), self.shared.clone());
        self.rt.spawn(async move {
            let r = join(&ep, &sh, inv).await;
            let mut live = sh.live.lock().unwrap();
            live.joining = false;
            live.message = Some(r.as_ref().map(|n| format!("Joined {n}. Syncing now.")).map_err(|e| format!("Joining failed: {e}")));
            drop(live);
            if r.is_ok() {
                sh.wake.notify_one();
            }
        });
        Ok(())
    }

    /// Change how other networks are reached. Takes effect when the service
    /// is started again.
    pub fn set_relay(&self, relay: Relay) -> Result<()> {
        relay.check()?;
        let mut st = self.shared.state.lock().unwrap();
        st.relay = relay;
        st.save()
    }

    /// Whether to keep syncing after the app's window closes.
    pub fn set_background(&self, on: bool) -> Result<()> {
        let mut st = self.shared.state.lock().unwrap();
        st.background = on;
        st.save()
    }

    /// Sync through this folder too (a path, or what the folder opener
    /// understands), or stop using one.
    pub fn set_folder(&self, folder: Option<String>) -> Result<()> {
        if let Some(f) = &folder {
            open_folder(&self.shared, f)?;
        }
        {
            let mut st = self.shared.state.lock().unwrap();
            st.folder = folder;
            st.save()?;
        }
        let mut live = self.shared.live.lock().unwrap();
        live.folder_stamps.clear();
        live.folder_written = None;
        live.folder_result = None;
        drop(live);
        self.sync_now();
        Ok(())
    }

    /// Take a device out of the group. Others learn of it when they sync.
    pub fn remove(&self, id: &str) -> Result<()> {
        let mut st = self.shared.state.lock().unwrap();
        if let Some(g) = &mut st.group {
            g.devices.retain(|d| d.id != id);
            if !g.removed.iter().any(|r| r.id == id) {
                g.removed.push(Removed { id: id.into(), at: now() });
            }
        }
        st.save()
    }

    /// Stop syncing on this device: forget the group (this device's data
    /// stays as it is).
    pub fn leave(&self) -> Result<()> {
        let mut st = self.shared.state.lock().unwrap();
        st.group = None;
        st.save()?;
        let mut live = self.shared.live.lock().unwrap();
        *live = Live::default();
        Ok(())
    }
}

impl Drop for Sync {
    fn drop(&mut self) {
        self.shared.stop.notify_one();
    }
}

async fn bind(sh: &Shared, mdns: bool) -> Result<Endpoint> {
    let (secret, relay, port) = {
        let st = sh.state.lock().unwrap();
        (st.secret.clone(), st.relay.clone(), st.port)
    };
    // the port listened on last time, if it is free, so the addresses the
    // other devices have stay right; any port otherwise
    let ep = match port {
        Some(p) => match builder(secret.clone(), &relay, Some(p))?.bind().await {
            Ok(ep) => ep,
            Err(_) => builder(secret, &relay, None)?.bind().await.map_err(|e| Error::Net(e.to_string()))?,
        },
        None => builder(secret, &relay, None)?.bind().await.map_err(|e| Error::Net(e.to_string()))?,
    };
    let bound = my_port(&ep);
    {
        let mut st = sh.state.lock().unwrap();
        // kept once there is a group (a new device's state isn't saved until then)
        if bound.is_some() && st.port != bound && st.group.is_some() {
            st.port = bound;
            st.save()?;
        }
    }
    if mdns {
        let mdns = MdnsAddressLookup::builder().build(ep.id()).map_err(|e| Error::Net(e.to_string()))?;
        ep.address_lookup().map_err(|e| Error::Net(e.to_string()))?.add(mdns);
    }
    Ok(ep)
}

fn builder(secret: iroh::SecretKey, relay: &Relay, port: Option<u16>) -> Result<iroh::endpoint::Builder> {
    // the Minimal preset publishes nothing; only the relay mode changes
    let mut b = Endpoint::builder(presets::Minimal).secret_key(secret).alpns(vec![ALPN_SYNC.to_vec(), ALPN_PAIR.to_vec(), ALPN_ASK.to_vec()]);
    if let Some(p) = port {
        let bad = |e: iroh::endpoint::InvalidSocketAddr| Error::Net(e.to_string());
        b = b
            .clear_ip_transports()
            .bind_addr((std::net::Ipv4Addr::UNSPECIFIED, p))
            .map_err(bad)?
            .bind_addr_with_opts((std::net::Ipv6Addr::UNSPECIFIED, p), iroh::endpoint::BindOpts::default().set_is_required(false))
            .map_err(bad)?;
    }
    b = match &relay {
        Relay::Off => b.relay_mode(RelayMode::Disabled),
        Relay::Public => b.relay_mode(RelayMode::Default),
        Relay::Own { url, cert_pem } => {
            let u: RelayUrl = url.trim().parse().map_err(|_| Error::Invalid(format!("\"{url}\" is not a relay address")))?;
            let mut b = b.relay_mode(RelayMode::Custom(RelayMap::from(u)));
            if let Some(pem) = cert_pem {
                b = b.ca_tls_config(iroh::tls::CaTlsConfig::embedded().with_extra_roots(certificates(pem)?));
            }
            b
        }
    };
    Ok(b)
}

/// The certificates in a PEM text (an own relay's self-signed certificate).
pub(crate) fn certificates(pem: &str) -> Result<Vec<rustls_pki_types::CertificateDer<'static>>> {
    use rustls_pki_types::pem::PemObject;
    let certs: Vec<_> = rustls_pki_types::CertificateDer::pem_slice_iter(pem.as_bytes())
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::Invalid("the certificate can't be read; paste it as PEM text (-----BEGIN CERTIFICATE-----)".into()))?;
    if certs.is_empty() {
        return Err(Error::Invalid("no certificate found; paste it as PEM text (-----BEGIN CERTIFICATE-----)".into()));
    }
    Ok(certs)
}

/// The relay this device is connected to, if any.
fn my_relay(ep: &Endpoint) -> Option<String> {
    ep.addr().relay_urls().next().map(|u| u.to_string())
}

/// The UDP port this device listens on (IPv4).
fn my_port(ep: &Endpoint) -> Option<u16> {
    ep.bound_sockets().iter().find(|a| a.is_ipv4()).map(|a| a.port())
}

fn my_addrs(ep: &Endpoint) -> Vec<SocketAddr> {
    ep.addr().ip_addrs().copied().collect()
}

fn dial_addr(id: EndpointId, addrs: impl IntoIterator<Item = SocketAddr>, relays: Vec<RelayUrl>) -> EndpointAddr {
    EndpointAddr::new(id).with_addrs(addrs.into_iter().map(TransportAddr::Ip).chain(relays.into_iter().map(TransportAddr::Relay)))
}

/// The relays another device may be reached through: the one it last said
/// it uses, then those this device uses itself. A device isn't always told
/// the other's (they paired before the relay was turned on, or its relay
/// changed while they were apart), and nothing is published to look it up.
/// With the public relays, all of them: each device connects to the
/// nearest, which may not be the same one.
fn relays_for(ep: &Endpoint, sh: &Shared, told: Option<&str>) -> Vec<RelayUrl> {
    let mine: Vec<RelayUrl> = match &sh.state.lock().unwrap().relay {
        Relay::Off => vec![],
        Relay::Public => iroh::defaults::prod::default_relay_map().urls(),
        Relay::Own { url, .. } => url.trim().parse().ok().into_iter().collect(),
    };
    let mut out: Vec<RelayUrl> = vec![];
    for u in told.and_then(|r| r.parse().ok()).into_iter().chain(ep.addr().relay_urls().cloned()).chain(mine) {
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

fn net<E: std::fmt::Display>(e: E) -> Error {
    Error::Net(e.to_string())
}

/// Write length-prefixed frames, then finish the stream.
async fn send_frames(send: &mut SendStream, frames: &[&[u8]]) -> Result<()> {
    for f in frames {
        send.write_all(&(f.len() as u32).to_be_bytes()).await.map_err(net)?;
        send.write_all(f).await.map_err(net)?;
    }
    send.finish().map_err(net)?;
    Ok(())
}

async fn recv_frames(recv: &mut RecvStream, n: usize) -> Result<Vec<Vec<u8>>> {
    let all = recv.read_to_end(MAX_BUNDLE + MAX_HEADER + 64).await.map_err(net)?;
    let mut out = vec![];
    let mut rest = &all[..];
    for _ in 0..n {
        if rest.len() < 4 {
            return Err(Error::Invalid("the other device sent too little".into()));
        }
        let len = u32::from_be_bytes(rest[..4].try_into().expect("4 bytes")) as usize;
        if rest.len() < 4 + len {
            return Err(Error::Invalid("the other device sent too little".into()));
        }
        out.push(rest[4..4 + len].to_vec());
        rest = &rest[4 + len..];
    }
    Ok(out)
}

#[derive(Serialize, Deserialize)]
struct PairRequest {
    token: String,
    name: String,
    addrs: Vec<String>,
    #[serde(default)]
    relay: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PairReply {
    Ok { key: String, name: String, devices: Vec<Device> },
    Refused { reason: String },
}

#[derive(Serialize, Deserialize)]
struct Hello {
    name: String,
    /// The devices the sender knows, itself included (with its addresses).
    devices: Vec<Device>,
    removed: Vec<Removed>,
}

/// The joining side of pairing: returns the inviter's name.
async fn join(ep: &Endpoint, sh: &Shared, inv: Invitation) -> Result<String> {
    let conn = tokio::time::timeout(Duration::from_secs(15), ep.connect(dial_addr(inv.inviter, inv.addrs.clone(), relays_for(ep, sh, inv.relay.as_deref())), ALPN_PAIR))
        .await
        .map_err(|_| Error::Net(format!("{} could not be reached; are both devices on the same network, with the invitation still open?", inv.name)))?
        .map_err(net)?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
    let name = sh.state.lock().unwrap().name.clone();
    let req = PairRequest { token: bundle::hex(&inv.token), name, addrs: my_addrs(ep).iter().map(|a| a.to_string()).collect(), relay: my_relay(ep) };
    send_frames(&mut send, &[&serde_json::to_vec(&req).expect("serialisable")]).await?;
    let reply = recv_frames(&mut recv, 1).await?;
    conn.close(0u32.into(), b"paired");
    match serde_json::from_slice::<PairReply>(&reply[0]).map_err(|_| Error::Invalid("the other device's reply can't be read".into()))? {
        PairReply::Refused { reason } => Err(Error::Invalid(reason)),
        PairReply::Ok { key, name, devices } => {
            let mut st = sh.state.lock().unwrap();
            let me = st.id().to_string();
            st.group = Some(Group { key: GroupKey::from_hex(&key)?, devices: devices.into_iter().filter(|d| d.id != me).collect(), removed: vec![] });
            st.port = st.port.or(my_port(ep));
            st.save()?;
            Ok(name)
        }
    }
}

async fn accept_loop(ep: Endpoint, sh: Arc<Shared>) {
    while let Some(incoming) = ep.accept().await {
        let sh = sh.clone();
        let ep = ep.clone();
        tokio::spawn(async move {
            let Ok(mut accepting) = incoming.accept() else { return };
            let Ok(alpn) = accepting.alpn().await else { return };
            let Ok(conn) = accepting.await else { return };
            let r = if alpn == ALPN_PAIR {
                answer_pairing(&ep, &sh, &conn).await
            } else if alpn == ALPN_SYNC && sh.opts.direct {
                answer_sync(&ep, &sh, &conn).await
            } else if alpn == ALPN_ASK {
                answer_request(&sh, &conn).await
            } else {
                Ok(())
            };
            if let Err(e) = r {
                sh.live.lock().unwrap().reached.insert(conn.remote_id().to_string(), false);
                let _ = e;
            }
            let _ = tokio::time::timeout(Duration::from_secs(5), conn.closed()).await;
        });
    }
}

/// The inviting side of pairing.
async fn answer_pairing(ep: &Endpoint, sh: &Shared, conn: &Connection) -> Result<()> {
    let (mut send, mut recv) = conn.accept_bi().await.map_err(net)?;
    let req: PairRequest = serde_json::from_slice(&recv_frames(&mut recv, 1).await?[0]).map_err(|_| Error::Invalid("bad pairing request".into()))?;
    let remote = conn.remote_id().to_string();
    // the token works once, before it expires
    let valid = {
        let mut live = sh.live.lock().unwrap();
        let ok = live.inviting.as_ref().is_some_and(|(inv, exp)| *exp > now() && bundle::unhex32(&req.token).is_some_and(|t| same(&t, &inv.token)));
        if ok {
            live.inviting = None;
        }
        ok
    };
    let reply = if !valid {
        PairReply::Refused { reason: "the invitation was already used, has expired, or was cancelled; make a new one".into() }
    } else {
        let mut st = sh.state.lock().unwrap();
        let me = Device { id: st.id().to_string(), name: st.name.clone(), addrs: my_addrs(ep).iter().map(|a| a.to_string()).collect(), added: now(), last_sync: None, relay: my_relay(ep) };
        let name: String = req.name.chars().take(80).collect();
        let g = st.group.as_mut().ok_or_else(|| Error::Invalid("no group".into()))?;
        g.removed.retain(|r| r.id != remote);
        g.devices.retain(|d| d.id != remote);
        let mut others = g.devices.clone();
        let relay = req.relay.filter(|r| r.parse::<RelayUrl>().is_ok());
        g.devices.push(Device { id: remote.clone(), name: name.clone(), addrs: req.addrs.iter().take(8).cloned().collect(), added: now(), last_sync: None, relay });
        let key = g.key.to_hex();
        others.push(me.clone());
        st.save()?;
        sh.live.lock().unwrap().message = Some(Ok(format!("{name} joined.")));
        PairReply::Ok { key, name: me.name, devices: others }
    };
    send_frames(&mut send, &[&serde_json::to_vec(&reply).expect("serialisable")]).await
}

/// Compare secrets without stopping at the first difference.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// This device's hello and sealed bundle.
/// What this device says about the group, with its key and id.
fn my_hello(ep: &Endpoint, sh: &Shared) -> Result<(Hello, GroupKey, String)> {
    let st = sh.state.lock().unwrap();
    let g = st.group.as_ref().ok_or_else(|| Error::Invalid("not paired".into()))?;
    let mut devices = g.devices.clone();
    for d in &mut devices {
        d.last_sync = None;
    }
    devices.push(Device { id: st.id().to_string(), name: st.name.clone(), addrs: my_addrs(ep).iter().map(|a| a.to_string()).collect(), added: 0, last_sync: None, relay: my_relay(ep) });
    Ok((Hello { name: st.name.clone(), devices, removed: g.removed.clone() }, g.key.clone(), st.id().to_string()))
}

/// This device's hello and sealed bundle.
fn outgoing(ep: &Endpoint, sh: &Shared) -> Result<(Vec<u8>, Vec<u8>)> {
    let (hello, key, me) = my_hello(ep, sh)?;
    let sealed = match &*sh.local.lock().unwrap() {
        Some(plain) => bundle::seal(&key, &me, plain)?,
        None => vec![],
    };
    Ok((serde_json::to_vec(&hello).expect("serialisable"), sealed))
}

/// Take in another device's hello and bundle.
fn incoming(sh: &Shared, remote: &str, hello: &[u8], sealed: &[u8]) -> Result<()> {
    let hello: Hello = serde_json::from_slice(hello).map_err(|_| Error::Invalid("the other device's message can't be read".into()))?;
    let st = sh.state.lock().unwrap();
    if !st.is_member(remote) {
        return Err(Error::Invalid("not in this group".into()));
    }
    let key = st.group.as_ref().expect("member of a group").key.clone();
    // open before taking anything else from it
    let plain = if sealed.is_empty() { None } else { Some(bundle::open(&key, remote, sealed)?) };
    drop(st);
    accept(sh, remote, hello, plain, true)
}

/// Take in what a member said (directly, or through the folder).
fn accept(sh: &Shared, remote: &str, hello: Hello, plain: Option<Vec<u8>>, direct: bool) -> Result<()> {
    let mut st = sh.state.lock().unwrap();
    if !st.is_member(remote) {
        return Err(Error::Invalid("not in this group".into()));
    }
    st.merge_members(&hello.devices, &hello.removed);
    let name = hello.name.chars().take(80).collect::<String>();
    if let Some(d) = st.group.as_mut().and_then(|g| g.devices.iter_mut().find(|d| d.id == remote)) {
        d.last_sync = Some(now());
        if !name.is_empty() {
            d.name = name.clone();
        }
    }
    st.save()?;
    drop(st);
    let mut live = sh.live.lock().unwrap();
    if direct {
        live.reached.insert(remote.into(), true);
    }
    if let Some(data) = plain {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        data.hash(&mut h);
        let hash = h.finish();
        if live.seen.insert(remote.into(), hash) != Some(hash) {
            sh.inbox.lock().unwrap().push(Received { from: name, data });
        }
    }
    Ok(())
}

async fn answer_sync(ep: &Endpoint, sh: &Shared, conn: &Connection) -> Result<()> {
    let remote = conn.remote_id().to_string();
    if !sh.state.lock().unwrap().is_member(&remote) {
        conn.close(1u32.into(), b"not paired");
        return Ok(());
    }
    let (mut send, mut recv) = conn.accept_bi().await.map_err(net)?;
    let f = recv_frames(&mut recv, 2).await?;
    incoming(sh, &remote, &f[0], &f[1])?;
    let (hello, sealed) = outgoing(ep, sh)?;
    send_frames(&mut send, &[&hello, &sealed]).await
}

/// Write one length-prefixed frame.
async fn write_frame(send: &mut SendStream, frame: &[u8]) -> Result<()> {
    send.write_all(&(frame.len() as u32).to_be_bytes()).await.map_err(net)?;
    send.write_all(frame).await.map_err(net)
}

/// Read one length-prefixed frame; None when the stream has ended.
async fn read_frame(recv: &mut RecvStream, max: usize) -> Result<Option<Vec<u8>>> {
    use iroh::endpoint::ReadExactError;
    let mut len = [0u8; 4];
    match recv.read_exact(&mut len).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(e) => return Err(net(e)),
    }
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(Error::Invalid("the other device sent too much".into()));
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.map_err(|e| match e {
        ReadExactError::FinishedEarly(_) => Error::Invalid("the other device sent too little".into()),
        e => net(e),
    })?;
    Ok(Some(buf))
}

/// Answer a member's request with the responder, streaming its replies.
async fn answer_request(sh: &Arc<Shared>, conn: &Connection) -> Result<()> {
    let remote = conn.remote_id().to_string();
    let name = {
        let st = sh.state.lock().unwrap();
        if !st.is_member(&remote) {
            conn.close(1u32.into(), b"not paired");
            return Ok(());
        }
        st.group.as_ref().and_then(|g| g.devices.iter().find(|d| d.id == remote)).map(|d| d.name.clone()).unwrap_or_default()
    };
    let Some(responder) = sh.opts.responder.clone() else {
        conn.close(NOT_OFFERED.into(), b"no requests taken");
        return Ok(());
    };
    let (mut send, mut recv) = conn.accept_bi().await.map_err(net)?;
    let request = read_frame(&mut recv, MAX_REQUEST).await?.ok_or_else(|| Error::Invalid("an empty request".into()))?;
    // unbounded: sending never blocks, so the responder may send from inside
    // another runtime (its own network calls); words come slower than they go
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let g = gone.clone();
    let work = tokio::task::spawn_blocking(move || {
        responder(&name, &request, &mut |frame| !g.load(std::sync::atomic::Ordering::Relaxed) && tx.send(frame.to_vec()).is_ok());
    });
    let mut tick = tokio::time::interval(STILL_WORKING);
    tick.tick().await;
    let r = loop {
        tokio::select! {
            f = rx.recv() => match f {
                Some(f) => {
                    if let Err(e) = write_frame(&mut send, &f).await {
                        break Err(e);
                    }
                    tick.reset();
                }
                None => break Ok(()),
            },
            _ = tick.tick() => {
                if let Err(e) = write_frame(&mut send, &[]).await {
                    break Err(e);
                }
            }
            _ = conn.closed() => break Err(Error::Net("the asking device went away".into())),
        }
    };
    if r.is_err() {
        // the responder hears it at its next frame, and stops
        gone.store(true, std::sync::atomic::Ordering::Relaxed);
        drop(rx);
    } else {
        send.finish().map_err(net)?;
    }
    let _ = work.await;
    r
}

/// Asks the group's other devices (from [`Sync::requester`]).
#[derive(Clone)]
pub struct Requester {
    shared: Arc<Shared>,
    rt: tokio::runtime::Handle,
    ep: Endpoint,
}

impl Requester {
    /// Send `request` to the device `id` of the group and pass each reply
    /// frame to `on_reply` until the device has finished, or `on_reply`
    /// returns false. An empty frame says only that the device is still
    /// working on it. Blocking: call it from a thread of its own.
    pub fn request(&self, id: &str, request: &[u8], on_reply: &mut dyn FnMut(&[u8]) -> bool) -> Result<()> {
        let d = {
            let st = self.shared.state.lock().unwrap();
            st.group.as_ref().and_then(|g| g.devices.iter().find(|d| d.id == id)).cloned().ok_or_else(|| Error::Invalid("that device isn't paired with this one".into()))?
        };
        if request.len() > MAX_REQUEST {
            return Err(Error::Invalid("the request is too large".into()));
        }
        let (ep, sh) = (&self.ep, &*self.shared);
        self.rt.block_on(async {
            let eid: EndpointId = d.id.parse().map_err(|_| Error::Invalid("a device id is damaged".into()))?;
            let addrs = d.addrs.iter().filter_map(|a| a.parse().ok());
            let conn = tokio::time::timeout(DIAL_TIMEOUT, ep.connect(dial_addr(eid, addrs, relays_for(ep, sh, d.relay.as_deref())), ALPN_ASK))
                .await
                .map_err(|_| Error::Net(format!("{} could not be reached", d.name)))?
                .map_err(net)?;
            let not_offered = |e: Error, conn: &Connection| match conn.close_reason() {
                Some(iroh::endpoint::ConnectionError::ApplicationClosed(c)) if c.error_code == NOT_OFFERED.into() => Error::Invalid(format!("{} doesn't take requests from other devices", d.name)),
                _ => e,
            };
            let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
            write_frame(&mut send, request).await.map_err(|e| not_offered(e, &conn))?;
            send.finish().map_err(net)?;
            loop {
                let frame = match tokio::time::timeout(SILENT_FOR, read_frame(&mut recv, MAX_REPLY)).await {
                    Err(_) => return Err(Error::Net(format!("{} stopped answering", d.name))),
                    Ok(r) => r.map_err(|e| not_offered(e, &conn))?,
                };
                let Some(frame) = frame else { break };
                if !on_reply(&frame) {
                    conn.close(0u32.into(), b"stopped");
                    return Ok(());
                }
            }
            conn.close(0u32.into(), b"done");
            Ok(())
        })
    }
}

async fn sync_with(ep: &Endpoint, sh: &Shared, d: &Device) -> Result<()> {
    let id: EndpointId = d.id.parse().map_err(|_| Error::Invalid("a device id is damaged".into()))?;
    let addrs = d.addrs.iter().filter_map(|a| a.parse().ok());
    let conn = tokio::time::timeout(DIAL_TIMEOUT, ep.connect(dial_addr(id, addrs, relays_for(ep, sh, d.relay.as_deref())), ALPN_SYNC)).await.map_err(|_| Error::Net(format!("{} could not be reached", d.name)))?.map_err(net)?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
    let (hello, sealed) = outgoing(ep, sh)?;
    send_frames(&mut send, &[&hello, &sealed]).await?;
    let f = recv_frames(&mut recv, 2).await?;
    incoming(sh, &d.id, &f[0], &f[1])?;
    conn.close(0u32.into(), b"done");
    Ok(())
}

async fn sync_all(ep: &Endpoint, sh: &Arc<Shared>) {
    let devices = match &sh.state.lock().unwrap().group {
        Some(g) if sh.opts.direct => g.devices.clone(),
        Some(_) => vec![],
        None => return,
    };
    folder_round(ep, sh).await;
    if devices.is_empty() {
        return;
    }
    sh.live.lock().unwrap().syncing = true;
    let tasks: Vec<_> = devices
        .into_iter()
        .map(|d| {
            let (ep, sh) = (ep.clone(), sh.clone());
            tokio::spawn(async move {
                let ok = sync_with(&ep, &sh, &d).await.is_ok();
                sh.live.lock().unwrap().reached.insert(d.id.clone(), ok);
            })
        })
        .collect();
    for t in tasks {
        let _ = t.await;
    }
    sh.live.lock().unwrap().syncing = false;
}

/// What a device keeps in the sync folder: its hello and its data, sealed
/// together.
#[derive(Serialize, Deserialize)]
struct Envelope {
    hello: Hello,
    /// The data, base64url.
    #[serde(default)]
    data: Option<String>,
}

fn open_folder(sh: &Shared, folder: &str) -> Result<Box<dyn DropBox>> {
    match &sh.opts.open_folder {
        Some(f) => f(folder),
        None => {
            let p = std::path::Path::new(folder);
            if !p.is_dir() {
                return Err(Error::Invalid(format!("{folder} is not a folder")));
            }
            Ok(Box::new(FsFolder::new(p)))
        }
    }
}

async fn folder_round(ep: &Endpoint, sh: &Arc<Shared>) {
    if sh.state.lock().unwrap().folder.is_none() {
        return;
    }
    let (ep, sh2) = (ep.clone(), sh.clone());
    let r = tokio::task::spawn_blocking(move || folder_exchange(&ep, &sh2)).await.unwrap_or_else(|e| Err(Error::Net(e.to_string())));
    sh.live.lock().unwrap().folder_result = Some(r.map(|()| now()).map_err(|e| e.to_string()));
}

/// Read the other devices' files in the sync folder, then write this one's
/// if it changed.
fn folder_exchange(ep: &Endpoint, sh: &Shared) -> Result<()> {
    let Some(name) = sh.state.lock().unwrap().folder.clone() else { return Ok(()) };
    if sh.state.lock().unwrap().group.is_none() {
        return Ok(());
    }
    let dropbox = open_folder(sh, &name)?;
    let (hello, key, me) = my_hello(ep, sh)?;
    let dir = folder::group_dir(&key);
    let mine = format!("{me}.{}", folder::EXT);
    let files = dropbox.list(&dir)?;
    let mut problems = vec![];
    for (file, stamp) in &files {
        let Some(id) = file.strip_suffix(&format!(".{}", folder::EXT)) else { continue };
        if *file == mine || sh.live.lock().unwrap().folder_stamps.get(file) == Some(stamp) {
            continue;
        }
        // a file from a device not (yet) in the group is left for later
        if !sh.state.lock().unwrap().is_member(id) {
            continue;
        }
        let take = || -> Result<()> {
            let bytes = dropbox.read(&dir, file)?;
            let env: Envelope = serde_json::from_slice(&bundle::open(&key, id, &bytes)?).map_err(|_| Error::Invalid(format!("{file} can't be read")))?;
            let data = match env.data {
                Some(d) => Some(crate::invite::unb64url(&d).ok_or_else(|| Error::Invalid(format!("{file} is damaged")))?),
                None => None,
            };
            accept(sh, id, env.hello, data, false)
        };
        // a bad file is reported, and read again next time; the others go on
        match take() {
            Ok(()) => {
                sh.live.lock().unwrap().folder_stamps.insert(file.clone(), *stamp);
            }
            Err(e) => {
                let who = sh.state.lock().unwrap().group.as_ref().and_then(|g| g.devices.iter().find(|d| d.id == id).map(|d| d.name.clone())).unwrap_or_else(|| "another device".into());
                problems.push(format!("{who}'s file in the sync folder: {e}"));
            }
        }
    }
    let env = Envelope { hello, data: sh.local.lock().unwrap().as_ref().map(|d| crate::invite::b64url(d)) };
    let json = serde_json::to_vec(&env).expect("serialisable");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut h);
    let hash = h.finish();
    let present = files.iter().any(|(f, _)| *f == mine);
    if !present || sh.live.lock().unwrap().folder_written != Some(hash) {
        dropbox.write(&dir, &mine, &bundle::seal(&key, &me, &json)?)?;
        sh.live.lock().unwrap().folder_written = Some(hash);
    }
    match problems.first() {
        Some(p) => Err(Error::Invalid(p.clone())),
        None => Ok(()),
    }
}
