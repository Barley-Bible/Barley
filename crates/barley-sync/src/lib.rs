//! Device sync for Barley (PLAN.md D32).
//!
//! Devices pair with an invitation (a QR code or text) and then exchange
//! their data directly, peer to peer, over iroh: QUIC with TLS 1.3 (rustls),
//! each device identified by an Ed25519 key. The data travels as sealed
//! bundles, XChaCha20-Poly1305 with a group key only the paired devices
//! have ([`bundle`]), so later carriers (relays, folders, WebDAV) only ever
//! hold ciphertext.
//!
//! No cryptography is implemented here: the primitives come from iroh,
//! rustls and RustCrypto; this crate only decides which key seals what.
//!
//! - [`bundle`]: sealing and opening a device's data.
//! - [`invite`]: the invitation shown to pair a device.
//! - [`state`]: this device's key and its group, in `sync.json`.
//! - [`service`]: the running service ([`Sync`]).

pub mod bundle;
pub mod folder;
pub mod invite;
pub mod service;
pub mod state;

pub use folder::{DropBox, FsFolder};
pub use service::{DeviceStatus, FolderOpener, Inviting, Options, Received, Requester, Responder, Status, Sync};
pub use state::Relay;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Net(String),
    #[error("random numbers are unavailable: {0}")]
    Random(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
