# GlassVPN

A from-scratch iOS proxy client: Rust core (no garbage collector, tiny
footprint) + a native SwiftUI shell styled after
[bilalgursen/liquid-glass](https://github.com/bilalgursen/liquid-glass)'s
glass-control logic and spring animations (reimplemented natively — the
original is a React/WebGL component kit and has no direct path onto iOS).

Rename this (`GlassVPN` appears in `ios/project.yml`, the bundle IDs, and
`rust/vpn-core/Cargo.toml`'s `authors`), set your own name as author, and
it's yours.

## Why this is actually low-RAM

The RAM a VPN/proxy app burns on iOS almost never comes from "Rust vs
Swift" — it comes from running a user-space TCP/IP stack inside the
Network Extension to turn raw IP packets into sockets (classic
"tun2socks"). This project skips that entirely:

- `vpn-core` runs a tiny local HTTP proxy on `127.0.0.1` (HTTP CONNECT
  for HTTPS, plain forwarding for HTTP — see `src/http_proxy.rs`).
  Earlier drafts of this used SOCKS5, which is the more natural fit, but
  `NEProxySettings` has no public SOCKS option on iOS — only
  `httpServer`/`httpsServer` — so HTTP CONNECT is what's actually
  available. Trade-off worth knowing: this only captures HTTP-proxy-aware
  traffic (URLSession, WebKit, most app networking) — raw sockets and some
  UDP can bypass it. A `NEPacketTunnelProvider` that reads/writes packets
  itself would capture everything, at the cost of the user-space TCP/IP
  stack (and RAM) this project deliberately avoids.
- The Network Extension just tells iOS "send matching app traffic to this
  local proxy" via `NEProxySettings` — no packet parsing, no per-packet
  copies, no embedded TCP/IP stack.
- Shadowsocks framing is handled with `aes-gcm`/`chacha20poly1305`
  directly (see `rust/vpn-core/src/crypto.rs`), not a large general-
  purpose crate — smaller dependency graph, smaller binary.

`ios/PacketTunnel` is the iOS 15+-compatible `NEPacketTunnelProvider`
that's actually wired into `project.yml` today.
`ios/PacketTunnel/FutureWork/TransparentProxyProvider.swift` is the same
idea built on `NETransparentProxyProvider` (iOS 17+, slightly lighter
still) — it's not wired into a target yet because it needs its own
separate extension target and an `NETransparentProxyManager`-based
activation path in `ConnectionModel`; see the comment at the top of that
file.

## Protocol status — please read before relying on this

| Protocol | Status |
|---|---|
| Shadowsocks (aes-256-gcm, chacha20-ietf-poly1305) | **Implemented.** Real handshake + AEAD framing, covered by `rust/vpn-core/tests/shadowsocks_integration.rs`. |
| VLESS (+ Reality) | Stub — `connect()` returns `NotImplemented`. See `rust/vpn-core/src/protocols/vless.rs` for why this is the hardest of the four (Reality needs uTLS-style control over the raw TLS handshake). |
| VMess | Stub. Fully specifiable in pure Rust — the most realistic one to implement next. |
| Trojan | Stub. Simplest of the remaining three (password hash + SOCKS5-style address inside plain TLS). |
| Hysteria2 | Stub. Biggest lift — custom QUIC + Brutal congestion control + salamander obfuscation. |

Happ/Incy-style apps get their protocol breadth from Xray-core/sing-box
(Go), not from a Rust crate ecosystem that doesn't really exist yet for
VLESS+Reality or Hysteria2. Two honest paths to full parity:

1. Implement the remaining protocols one at a time in `src/protocols/`,
   in the order above.
2. Cross-compile sing-box for iOS (`gomobile bind`) and call it through
   the same `Outbound` trait, keeping Rust for the tunnel glue and Swift
   for UI. Gets you full protocol parity fastest, at the cost of
   shipping a Go binary alongside the Rust one.

Adding a protocol never touches the HTTP-proxy front-end or the tunnel
plumbing — it only means filling in one file under `src/protocols/` and
making `config::build_outbound` construct it.

## Building locally

```bash
# 1. Rust core, for the simulator (fastest local loop):
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
cargo build --release --target aarch64-apple-ios-sim --manifest-path rust/vpn-core/Cargo.toml
cargo test --manifest-path rust/vpn-core/Cargo.toml   # crypto + handshake tests

# 2. Package the xcframework (device + sim slices):
cargo build --release --target aarch64-apple-ios --manifest-path rust/vpn-core/Cargo.toml
xcodebuild -create-xcframework \
  -library rust/target/aarch64-apple-ios/release/libvpn_core.a -headers rust/include \
  -library rust/target/aarch64-apple-ios-sim/release/libvpn_core.a -headers rust/include \
  -output ios/Frameworks/VPNCore.xcframework

# 3. Generate and open the Xcode project (needs XcodeGen: brew install xcodegen):
cd ios && xcodegen generate && open GlassVPN.xcodeproj
```

## CI (`.github/workflows/ios-build.yml`)

Every push/PR: builds `vpn-core` for `aarch64-apple-ios` +
`aarch64-apple-ios-sim`, assembles the xcframework, generates the Xcode
project, and produces an **unsigned verification archive** — this proves
the whole thing compiles and links, but an unsigned archive is not an
installable IPA.

### Signing, so you can actually install this

Add these as repo secrets (Settings → Secrets and variables → Actions),
and the workflow's signed-export steps switch on automatically:

- `APPLE_P12_BASE64` — your distribution certificate, exported as a
  `.p12` and base64-encoded (`base64 -i cert.p12 | pbcopy`).
- `APPLE_P12_PASSWORD` — that `.p12`'s export password.
- `APPLE_PROVISIONING_PROFILE_BASE64` — an ad-hoc provisioning profile
  covering both bundle IDs (`app.glasstun` and `app.glasstun.PacketTunnel`),
  base64-encoded, that includes the Network Extension + App Group
  entitlements.
- `APPLE_TEAM_ID` — your 10-character Apple Developer Team ID.

You need a paid Apple Developer account for the Network Extension
entitlement — there's no way around that part, it's Apple's requirement,
not this project's.

## The App Group

Both targets share `group.app.glasstun` (see the two `.entitlements`
files and `ios/Shared/ActiveConfig.swift`) — if you rename the bundle ID,
rename this too, and create the matching App Group in your Apple
Developer account.

## Design: what's genuinely reused vs. reimplemented

`bilalgursen/liquid-glass` is a React + WebGL2 component library — not
something you can link into a native iOS app. What's carried over here
is the *logic*: four verbs (Press / Flip / Travel / Merge), each with its
own spring curve, mapped onto native SwiftUI in
`ios/GlassVPN/UI/GlassStyle.swift` and friends. It's MIT-licensed, so a
literal port would also be fine license-wise — it's the platform (not
the license) that rules out reusing the code directly.
