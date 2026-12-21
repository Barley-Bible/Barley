# Device sync trial: iroh (2026-12-04)

Question (PLAN D32): can Barley devices find each other and exchange data
with iroh, on Linux and Android, within our licence rules?

`src/main.rs`: `sync-spike listen [--relay]` / `dial ID [--relay] [--addr IP:PORT] [--bytes N]`.
Dependencies: `iroh` 1.6.0 (default features off, `tls-ring`) and
`iroh-mdns-address-lookup` 0.6.1, both MIT OR Apache-2.0, by n0.

## Results

| Test | Result |
|---|---|
| Linux ↔ Linux, same network, no relay, found by id through mDNS | connected in 0.2 s, direct; 1 MB and 20 MB intact (20 MB in about 1 s) |
| Android emulator (x86_64) → Linux, no relay, address given | connected in 6 ms, direct; 5 MB intact in 0.3 s |
| Linux ↔ Linux, public relay, dialled by id only | connected in 1.1 s over the relay, then upgraded to direct |
| Android emulator → Linux, public relay, dialled by id only | connected in 0.5 s, relay then direct; 1 MB intact |
| Build for aarch64- and x86_64-linux-android (NDK r30, API 26) | builds, no changes needed |
| Size (aarch64, stripped) | 13 MB executable, 5.3 MB compressed: about 3-5 MB more in the APK per architecture (it shares rustls/ring with what Barley has) |

mDNS can't cross the emulator's NAT, so the emulator was given the address;
on a real phone on the same Wi-Fi, discovery should work as between the two
Linux processes. To check on a real phone.

## Findings

- **Licence (open):** iroh always depends on `webpki-roots` /
  `webpki-root-certs` (Mozilla's CA list as data, CDLA-Permissive-2.0), not
  optional in `iroh-relay` 1.6.0 or `n0-dns-resolver`. CDLA-Permissive-2.0
  is not OSI/FSF-approved, so `cargo deny` refuses it under D22's rule until
  the user decides. Everything else passes.
- **Privacy:** iroh's `N0` preset publishes each device's addresses,
  including the public IP, to n0's DNS lookup (pkarr) so others can find it
  by id. Barley doesn't need that: same-network sync uses the `Minimal`
  preset with mDNS and no relay (nothing leaves the network), and with the
  relay turned on, paired devices tell each other their relay at pairing
  and dial `id + relay URL`, so nothing is published.
- **Android context:** run as a bare executable, iroh's DNS resolver and
  `netdev` panic in some threads ("android context was not initialized",
  `ndk-context`); the transfers still completed. Inside the app
  `android-activity` initialises that context. Check when integrating.
- iroh's handshake authenticates both ends by Ed25519 key (TLS 1.3 with raw
  public keys), so a device accepts only keys paired with it; the relay
  passes encrypted QUIC packets.

## Which path carries the data (2026-12-05)

With the public relay on and both ends on the same network, dialled by id
only, 20 MB went: 11-15 KB through the relay (the first packets, while the
direct path was found), 19.98 MB direct, and the direct path stayed in use
(`Path::is_selected`). So a relay costs nothing at home but the first
moments; while sync runs with a relay on, the device does keep a connection
to its relay, so the relay sees when it is online and from which address.
