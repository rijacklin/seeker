# ADR-0004: Root of trust, roster and enrollment

- **Status:** Accepted (sub-questions listed under "Pending"). Section 3 is refined by
  [ADR-0016](0016-tls-identity-and-swappable-security.md).
- **Date:** 2026-12-04
- **Resolves:** the open question in [ADR-0002](0002-workers-do-not-trust-the-coordinator.md)

## Context

ADR-0002 says a compromised coordinator must not be able to run anything a worker's owner didn't
authorize. That only holds if the coordinator also can't decide *whose keys are trusted*. If the
coordinator distributes submitter keys, runs the certificate authority, or enrolls workers on its
own, it can insert its own key, impersonate a worker, or receive a namespace's tasks and return
made-up results.

## Decision

### 1. One root of trust: owner root keys signing a roster

```
owner root key(s) ──signs──► roster  (coordinator key, members + roles, workers, invites)
member key        ──signs──► job manifests
worker key        ──signs──► results
mTLS: each side's key must appear in the roster
```

- Root keys live on **owner devices**, in the OS keychain or TPM in the MVP.
- The **roster** is hash-chained, versioned and append-only. Workers refuse any roster older than
  the newest they've seen, which blocks rollback attacks.
- **Any one** root key signs everyday roster changes. **Changing the root keys themselves needs
  2-of-n** once there are two or more root keys.
- Roster changes are modelled as **requests that a separate device approves**, never as something
  the CLI edits and signs in place. This lets a phone become the approving device later without a
  protocol change.

### 2. Claiming a coordinator

1. `seeker coordinator up` starts an **unclaimed** coordinator. It accepts exactly one kind of
   request: a claim presenting its claim code. This is the Plex / Home Assistant / UniFi pattern.
2. `seeker init --claim <host>` on an owner device checks the coordinator's fingerprint and creates
   the root key in the OS keychain or TPM.
3. The owner device signs the first roster (root key, coordinator key, owner device) and shows the
   **recovery code** once.

**Single-device mode** (`init` on the coordinator host) is an allowed downgrade for one-machine
users:

- `seeker status` warns "root key is on the coordinator host".
- A command moves the key to another device later.

**Known gap:** if the coordinator host also holds a member key, a compromised coordinator host can
submit jobs. Guidance: submit jobs from a device that isn't the coordinator, or give the coordinator
host a restricted member role (built-in job types only).

### 3. No certificate authority

A coordinator-run CA would be a second, weaker root of trust. Instead:

- A device's TLS identity **is** its device key, presented as a self-signed certificate or a raw
  public key (RFC 7250).
- Each side checks the other's key against the roster (custom rustls verifier).
- Trust model: WireGuard, SSH `known_hosts` and Tailscale node keys, made stronger by a signed roster.

### 4. The coordinator can't vouch for workers

- Worker keys enter the roster **only** through root-authorized changes.
- Workers sign their results. Clients verify those signatures against the roster.
- **v1:** result integrity against a compromised coordinator.
- **Later:** input confidentiality against the coordinator (encrypting each task to the worker's key).

### 5. Signature algorithms

The roster accepts **Ed25519 and ECDSA P-256** for root and device keys. The Secure Enclave and most
TPMs only support P-256. Each key entry declares its algorithm; a verifier never takes the algorithm
from the signature or the message.

### 6. Future layer: the Seeker mobile app as a root device (not MVP)

The root key will eventually live in a native Seeker app (iOS first, Android later). In the MVP the
root key stays in the laptop's keychain or TPM, and the phone later joins as an extra root device.
The MVP must not need a protocol change for this, which is why sections 1 and 5 require approval
requests and P-256 support.

Design rules, recorded now so they shape the protocol:

- **What you see is what you sign.** The approving device builds its description from the exact
  roster entry it's about to sign, never from text supplied by the coordinator or the requesting
  device.
- **Matching codes.** The approval screen shows a code that must match the one on the requesting
  device. This defends against approval-fatigue attacks (Uber breach, 2022; number matching in
  Microsoft Authenticator and Duo).
- **Setup by QR code.** `seeker coordinator up` shows a QR code with the claim code and coordinator
  fingerprint. The app scans it, asks for Face ID, creates the root key in the Secure Enclave, signs
  the first roster and shows the recovery code.
- **Push notifications need a relay.** Apple's push service requires a server holding Apple
  credentials. The relay is optional, its payloads carry no information ("open the app"), and there's
  a fallback without push. It would be Seeker's first hosted dependency.
- **A phone is never the only root.** Pair it with a second root (laptop TPM or YubiKey) and require
  k-of-n signatures to change the root keys. The recovery code remains the last resort.
- **Implementation:** the Rust core compiled for iOS via Mozilla `uniffi`, reusing `seeker-core`'s
  roster and signing code; StrongBox-backed keys on Android. Precedent: Krypton (KryptCo, later
  Akamai) kept SSH and code-signing keys on the phone with an approval for each use.
- **Reachability:** while v1 is LAN-only, the phone can approve only on the home network. A remote
  relay (deferred; see the pending topology decision) would cover this.

**Rejected alternatives for the root-device role**

- **Passkeys / WebAuthn:** the OS prompt can't show what is being signed, and iCloud syncs passkeys
  by default.
- **A YubiKey alone:** it has no display, so the owner can't see what they're signing. (It remains
  acceptable as a *second* root alongside a device that has a display.)

## Pending (to be settled in follow-up decisions)

- **Resolved by [ADR-0005](0005-invites-freshness-recovery-and-credential-lifetimes.md):** invite
  mechanism, roster freshness, recovery code, claim hardening, credential lifetimes.
- **Resolved by [ADR-0007](0007-roles-and-authorization.md):** roles, the restricted member role,
  and sharing workers across namespaces.

## Consequences

**Positive**

- One root of trust instead of two. A compromised coordinator can deny service and see metadata,
  but can't run code, add workers, add members or forge results.
- No CA to operate, rotate or protect.
- The protocol is ready for a phone as root device without changes.

**Negative / costs**

- The golden path needs an owner device separate from the coordinator host for full protection.
  Single-device mode exists, but it's weaker and has to say so.
- Two signature algorithms means two verification paths to test, and the algorithm-binding rule must
  be enforced everywhere.
- Losing every root device and the recovery code means losing the namespace. That's deliberate:
  there's no back door.

## References

- Tailscale, Tailnet Lock.
- J. Samuel, N. Mathewson, J. Cappos, R. Dingledine, "Survivable Key Compromise in Software Update
  Systems" (TUF), CCS 2010.
- M. Melara et al., "CONIKS: Bringing Key Transparency to End Users", USENIX Security 2015.
- RFC 6962 (Certificate Transparency); RFC 7250 (raw public keys in TLS).
- J. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017.
- Krypton / KryptCo; Mozilla `uniffi`.
- Number matching: Microsoft Authenticator, Duo. Uber breach (2022): approval-fatigue attack.
- Claim patterns: Plex claim tokens, Home Assistant onboarding, UniFi device adoption.
