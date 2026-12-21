//! Trial: can two Barley devices find each other and talk with iroh?
//!
//! - `sync-spike listen [--relay]`: wait for devices, read what they send,
//!   answer with its length and a hash.
//! - `sync-spike dial ID [--relay] [--addr IP:PORT] [--bytes N]`: connect to a
//!   device by its id and send N bytes.
//!
//! Without `--relay` nothing leaves the local network: no relay, nothing
//! published, addresses found by mDNS (or given with `--addr`). With
//! `--relay`, iroh's public relays and address lookup are used.

use std::time::Instant;

use anyhow::{Context, Result, bail};
use iroh::endpoint::{Connection, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey, TransportAddr};
use iroh_mdns_address_lookup::MdnsAddressLookup;

const ALPN: &[u8] = b"barley/sync-spike/0";

async fn endpoint(relay: bool) -> Result<Endpoint> {
    let key = SecretKey::generate();
    let ep = if relay {
        Endpoint::builder(presets::N0).secret_key(key).alpns(vec![ALPN.to_vec()]).bind().await?
    } else {
        Endpoint::builder(presets::Minimal).secret_key(key).relay_mode(RelayMode::Disabled).alpns(vec![ALPN.to_vec()]).bind().await?
    };
    let mdns = MdnsAddressLookup::builder().build(ep.id())?;
    ep.address_lookup()?.add(mdns);
    Ok(ep)
}

fn paths(conn: &Connection) -> String {
    conn.paths()
        .iter()
        .map(|p| {
            let st = p.stats();
            format!("{}{} sent {} KB", if p.is_relay() { "relay" } else { "direct" }, if p.is_selected() { " (in use)" } else { "" }, st.udp_tx.bytes / 1024)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A small checksum, so both sides can see the bytes arrived intact.
fn sum(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let relay = args.iter().any(|a| a == "--relay");
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    match args.first().map(String::as_str) {
        Some("listen") => {
            let ep = endpoint(relay).await?;
            if relay {
                ep.online().await;
            }
            println!("id {}", ep.id());
            for a in ep.addr().addrs.iter() {
                println!("addr {a:?}");
            }
            while let Some(incoming) = ep.accept().await {
                let conn = match incoming.accept() {
                    Ok(a) => a.await?,
                    Err(e) => {
                        eprintln!("refused: {e}");
                        continue;
                    }
                };
                tokio::spawn(async move {
                    let r: Result<()> = async {
                        let (mut send, mut recv) = conn.accept_bi().await?;
                        let data = recv.read_to_end(64 << 20).await?;
                        println!("from {} over {}: {} bytes, sum {:x}", conn.remote_id().fmt_short(), paths(&conn), data.len(), sum(&data));
                        send.write_all(format!("{} {:x}", data.len(), sum(&data)).as_bytes()).await?;
                        send.finish()?;
                        conn.closed().await;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = r {
                        eprintln!("connection: {e:#}");
                    }
                });
            }
        }
        Some("dial") => {
            let id: EndpointId = args.get(1).context("dial ID")?.parse()?;
            let n: usize = opt("--bytes").map(|s| s.parse()).transpose()?.unwrap_or(1 << 20);
            let ep = endpoint(relay).await?;
            let mut addr = EndpointAddr::new(id);
            if let Some(a) = opt("--addr") {
                addr.addrs.insert(TransportAddr::Ip(a.parse()?));
            }
            let t = Instant::now();
            let conn = tokio::time::timeout(std::time::Duration::from_secs(20), ep.connect(addr, ALPN)).await.context("no connection in 20 s")??;
            let connected = t.elapsed();
            let data: Vec<u8> = (0..n).map(|i| (i * 31 % 251) as u8).collect();
            let (mut send, mut recv) = conn.open_bi().await?;
            send.write_all(&data).await?;
            send.finish()?;
            let reply = String::from_utf8(recv.read_to_end(1000).await?)?;
            let total = t.elapsed();
            println!("connected in {connected:?} over {}; sent {n} bytes in {total:?}; reply {reply}", paths(&conn));
            if reply != format!("{} {:x}", n, sum(&data)) {
                bail!("the reply doesn't match what was sent");
            }
            conn.close(0u32.into(), b"done");
            ep.close().await;
        }
        _ => bail!("usage: sync-spike listen [--relay] | dial ID [--relay] [--addr IP:PORT] [--bytes N]"),
    }
    Ok(())
}
