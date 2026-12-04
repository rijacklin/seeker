# ADR-0006: Network topology

- **Status:** Accepted
- **Date:** 2026-12-04

## Context

Seeker starts on a home LAN and has to end up in data centers, and possibly behind a hosted control
plane, without changing the protocol. Worker machines sit behind NAT, home routers and data-center
firewalls. Asking users to open inbound ports on every worker would break the 5-minute golden path.

## Decision

1. **Workers and clients only connect outbound.** Every connection is initiated *to* the
   coordinator; nothing ever connects to a worker. This matches the pull model and gets through NAT
   and firewalls with no configuration. Precedents: GitHub Actions self-hosted runners, Buildkite
   agents and Azure Pipelines agents all poll outbound.
2. **v1 is LAN-only.** Only the coordinator listens for connections.
3. **Finding the coordinator.** Addresses come from the claim string or invite token. On a LAN,
   **mDNS** is a fallback for when DHCP changes the coordinator's IP. This is safe because the
   coordinator's key is pinned (ADR-0004): a spoofed mDNS answer can only cause a failed connection,
   never misplaced trust.
4. **Nothing in the protocol assumes a LAN.** The coordinator's address is a URL, not a broadcast,
   and identity comes from keys, never IP addresses.
5. **Data goes through the coordinator in v1.** Inputs and results go through the coordinator's
   blob store. Transfer directly between workers is deferred. Content hashes (ADR-0002) make the
   source of the bytes irrelevant, so it can be added later without changing the trust model.
6. **Self-hosted only.** A hosted control plane stays possible. Under ADR-0002 and ADR-0004 it
   couldn't run code, add workers or forge results.

## Deferred

- **A relay for workers and owner devices off the LAN**, modeled on Tailscale's DERP relays. Mobile
  approvals away from home (ADR-0004) depend on it.
- **The push-notification relay** for the mobile app (ADR-0004). It would be Seeker's first hosted
  dependency, and is optional.
- **Peer-to-peer data distribution** between workers.

## Consequences

**Positive**

- No inbound ports on workers, and no network configuration in the golden path.
- The same protocol works later through a relay or a hosted control plane.

**Negative / costs**

- The coordinator host needs one inbound port, so on Windows it needs one firewall rule.
- With all data going through the coordinator in v1, its network link becomes the bottleneck for
  large inputs such as model weights. Caching on workers by content hash softens this.
- Remote workers and approving from a phone away from home both wait for the relay.
