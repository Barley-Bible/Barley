//! Pairing and syncing through the user's own relay, with a self-signed
//! certificate, when the devices know nothing of each other's addresses.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use barley_sync::invite::Invitation;
use barley_sync::state::State;
use barley_sync::{Options, Relay, Sync};
use iroh_relay::server::{CertConfig, RelayConfig, RelayUrls, Server, ServerConfig, TlsConfig};

fn wait(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn pem(der: &[u8]) -> String {
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::new();
    for c in der.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, &x)| n | (x as u32) << (16 - 8 * i));
        for i in 0..4 {
            b64.push(if i <= c.len() { B[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    let lines: Vec<&str> = b64.as_bytes().chunks(64).map(|l| std::str::from_utf8(l).unwrap()).collect();
    format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", lines.join("\n"))
}

#[test]
fn pair_and_sync_through_an_own_relay() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (certs, server_config) = iroh_relay::server::testing::self_signed_tls_certs_and_config();
    let (server, url) = rt.block_on(async {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let tls = TlsConfig::from_https_listener(listener, CertConfig::Manual { server_config }).unwrap();
        let url = format!("https://{}", tls.https_bind_addr);
        let mut relay = RelayConfig::new((Ipv4Addr::LOCALHOST, 0));
        relay.tls = Some(tls);
        relay.relay_urls = Some(RelayUrls::new([url.parse().unwrap()]).unwrap());
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        let server = Server::spawn(config).await.unwrap();
        (server, url)
    });
    let cert = pem(&certs[0]);

    let d = std::env::temp_dir().join(format!("barley-sync-relay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let start = |dev: &str, relay: Relay| {
        let path = d.join(dev).join("sync.json");
        let mut st = State::load(&path, dev).unwrap();
        st.relay = relay;
        st.save().unwrap();
        Sync::start_with(&path, dev, Options { mdns: false, ..Default::default() }).unwrap()
    };
    let own = Relay::Own { url: url.clone(), cert_pem: Some(cert.clone()) };
    assert!(Relay::Own { url: "http://example.org".into(), cert_pem: None }.check().is_err(), "https only");
    assert!(Relay::Own { url: url.clone(), cert_pem: Some("not a certificate".into()) }.check().is_err());

    let a = start("a", own.clone());
    let b = start("b", own.clone());
    wait("A to reach its relay", 20, || a.status().relay.is_some());
    assert_eq!(a.status().relay_setting, own);

    // B is told only A's id and relay, no addresses
    let mut inv = Invitation::parse(&a.invite().unwrap()).unwrap();
    assert!(inv.relay.is_some(), "the invitation names the relay");
    inv.addrs.clear();
    b.join(&inv.to_text()).unwrap();
    wait("B to join through the relay", 30, || b.status().paired && !b.status().joining);
    assert!(b.status().message.as_ref().is_some_and(|m| m.is_ok()), "{:?}", b.status());

    a.set_local(b"through the relay".to_vec());
    b.sync_now();
    let mut got = vec![];
    wait("B to receive A's data", 30, || {
        got.extend(b.take_received());
        got.iter().any(|r| r.data == b"through the relay")
    });

    // a device that doesn't trust the self-signed certificate can't use it
    let c = start("c", Relay::Own { url, cert_pem: None });
    std::thread::sleep(Duration::from_secs(3));
    assert!(c.status().relay.is_none(), "the relay's certificate isn't trusted without being given");

    drop((a, b, c));
    drop(server);
}

/// One device on "same network only", the other with a relay: on the same
/// network they still sync, whichever of them starts the exchange.
#[test]
fn mixed_settings_sync_on_the_same_network() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (certs, server_config) = iroh_relay::server::testing::self_signed_tls_certs_and_config();
    let (server, url) = rt.block_on(async {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let tls = TlsConfig::from_https_listener(listener, CertConfig::Manual { server_config }).unwrap();
        let url = format!("https://{}", tls.https_bind_addr);
        let mut relay = RelayConfig::new((Ipv4Addr::LOCALHOST, 0));
        relay.tls = Some(tls);
        relay.relay_urls = Some(RelayUrls::new([url.parse().unwrap()]).unwrap());
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        (Server::spawn(config).await.unwrap(), url)
    });
    let d = std::env::temp_dir().join(format!("barley-sync-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let start = |dev: &str, relay: Relay| {
        let path = d.join(dev).join("sync.json");
        let mut st = State::load(&path, dev).unwrap();
        st.relay = relay;
        st.save().unwrap();
        Sync::start(&path, dev).unwrap()
    };
    let local = start("local", Relay::Off);
    let relayed = start("relayed", Relay::Own { url, cert_pem: Some(pem(&certs[0])) });
    wait("the relayed device to reach its relay", 20, || relayed.status().relay.is_some());

    // pairing: the local-only device joins the relayed one, and the other way round works too
    local.join(&relayed.invite().unwrap()).unwrap();
    wait("pairing", 30, || local.status().paired && !local.status().joining);
    assert!(local.status().message.as_ref().is_some_and(|m| m.is_ok()), "{:?}", local.status());

    for (round, (starter, other)) in [(&local, &relayed), (&relayed, &local)].into_iter().enumerate() {
        let (a, b) = (format!("round {round} from the starter"), format!("round {round} from the other"));
        starter.set_local(a.clone().into_bytes());
        other.set_local(b.clone().into_bytes());
        starter.sync_now();
        let (mut got_s, mut got_o) = (vec![], vec![]);
        wait(&format!("round {round}"), 30, || {
            got_s.extend(starter.take_received());
            got_o.extend(other.take_received());
            got_s.iter().any(|r| r.data == b.as_bytes()) && got_o.iter().any(|r| r.data == a.as_bytes())
        });
    }
    drop((local, relayed));
    drop(server);
}

/// Paired on the same network before either used a relay, so neither was
/// told the other's; then both turn the relay on and one leaves home (no
/// address of the other works). Each still reaches the other through the
/// relay it uses itself, even holding a wrong one for the other.
#[test]
fn devices_paired_before_the_relay_was_on_reach_each_other_through_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (certs, server_config) = iroh_relay::server::testing::self_signed_tls_certs_and_config();
    let (server, url) = rt.block_on(async {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let tls = TlsConfig::from_https_listener(listener, CertConfig::Manual { server_config }).unwrap();
        let url = format!("https://{}", tls.https_bind_addr);
        let mut relay = RelayConfig::new((Ipv4Addr::LOCALHOST, 0));
        relay.tls = Some(tls);
        relay.relay_urls = Some(RelayUrls::new([url.parse().unwrap()]).unwrap());
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        (Server::spawn(config).await.unwrap(), url)
    });
    relay_turned_on_after_pairing("later", Relay::Own { url, cert_pem: Some(pem(&certs[0])) });
    drop(server);
}

/// The same through iroh's public relays (needs the internet):
/// `cargo test --test relay -- --ignored`.
#[test]
#[ignore]
fn devices_paired_before_the_public_relay_was_on_reach_each_other_through_it() {
    relay_turned_on_after_pairing("later-public", Relay::Public);
}

fn relay_turned_on_after_pairing(tag: &str, relay: Relay) {
    let d = std::env::temp_dir().join(format!("barley-sync-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let path = |dev: &str| d.join(dev).join("sync.json");
    let start = |dev: &str, relay: Relay| {
        let mut st = State::load(&path(dev), dev).unwrap();
        st.relay = relay;
        st.save().unwrap();
        Sync::start_with(&path(dev), dev, Options { mdns: false, ..Default::default() }).unwrap()
    };
    let (a, b) = (start("a", Relay::Off), start("b", Relay::Off));
    b.join(&a.invite().unwrap()).unwrap();
    wait("pairing on the same network", 30, || b.status().paired && !b.status().joining);
    assert!(b.status().message.as_ref().is_some_and(|m| m.is_ok()), "{:?}", b.status());
    drop((a, b));
    std::thread::sleep(Duration::from_secs(1));

    // both turn the relay on; away from home, the addresses they knew are gone
    for dev in ["a", "b"] {
        let mut st = State::load(&path(dev), dev).unwrap();
        let g = st.group.as_mut().expect("paired");
        assert!(g.devices.iter().all(|x| x.relay.is_none()), "no relay was known when they paired");
        for x in &mut g.devices {
            x.addrs.clear();
            // B even has a wrong one for A (one it can't reach)
            if dev == "b" {
                x.relay = Some("https://127.0.0.1:9/".into());
            }
        }
        st.save().unwrap();
    }
    let (a, b) = (start("a", relay.clone()), start("b", relay));
    wait("both to reach the relay", 30, || a.status().relay.is_some() && b.status().relay.is_some());
    a.set_local(b"after leaving home".to_vec());
    b.sync_now();
    let mut got = vec![];
    wait("B to receive A's data through the relay", 30, || {
        got.extend(b.take_received());
        got.iter().any(|r| r.data == b"after leaving home")
    });
}
