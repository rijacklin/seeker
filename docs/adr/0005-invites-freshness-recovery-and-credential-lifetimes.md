# ADR-0005: Invites, roster freshness, recovery and credential lifetimes

- **Status:** Accepted
- **Date:** 2026-12-04
- **Resolves:** the pending enrollment items in
  [ADR-0004](0004-root-of-trust-roster-and-enrollment.md) (D4a–D4e)

## Context

ADR-0004 made owner root keys and a signed, append-only roster the single root of trust. Five
details were left open:

- how new devices join
- how workers learn about revocations that a compromised coordinator might withhold
- what the recovery code can do
- how an unclaimed coordinator is protected
- how long credentials live

## Decision

### 1. Invites: the default depends on the role (D4a)

An invite is a roster-change request approved by an owner device (ADR-0004, section 1). For
low-privilege roles the approval is given **in advance**; for higher-privilege roles it's given **for
each join**.

| Role | Default | Mechanism |
|---|---|---|
| `worker` | Approved in advance | `seeker invite` creates a one-time **invite key** K. An owner root key signs a roster entry giving K limited authority: role, namespace, maximum uses, expiry. The token carries the coordinator addresses, the root and coordinator fingerprints, and **K's private key**. `seeker join` generates a device key and signs its own roster entry with K. The coordinator only relays it and never holds K's private key, so it can't forge joins. Defaults: **single use, 1 hour**. `--uses N --ttl` for fleets. |
| `member` | Approve each join | `seeker join` shows a matching code. The owner approves on an owner device after checking that the codes match. |
| New root key | Approve each join, always | As for `member`, plus the 2-of-n rule for changing root keys. |

An invite token is a **bearer secret**: whoever holds it can join until it's used up or expires.
That's why it's short-lived and single-use by default.

Precedents for limited delegation: Macaroons (Birgisson et al., NDSS 2014), Biscuit tokens, and
Tailnet Lock's pre-signed auth keys.

### 2. Roster freshness against freeze attacks (D4b)

Workers refuse older rosters, but a compromised coordinator can **stop delivering newer ones**. For
example, it can keep serving a roster that still contains a revoked key (a *freeze attack*, TUF).

- **Roster expiry.** Every roster version carries an expiry, **7 days** by default. Warnings begin
  **48 hours** before it.
- **Fail closed.** Workers holding an expired roster accept **no new tasks**. Attempts already
  running may finish.
- **A freshness key handles renewal.** The root delegates renewal to a freshness key on an owner
  device, so a phone root doesn't need a weekly approval. That key can only sign "extend the expiry
  of roster version V". It can't change membership, roles or keys. In single-device mode it lives on
  the coordinator host, which `seeker status` already warns about. This is TUF's timestamp role, held
  by the owner rather than the coordinator.
- **Submitters carry freshness.** Each job manifest names the roster version it was signed against.
  A worker must hold at least that version before running the task. One honest submission pushes the
  latest roster onto every worker that runs it.
- **Deferred:** workers comparing roster versions with each other (the gossip used by Certificate
  Transparency and CONIKS) to detect a coordinator showing different rosters to different workers.

Rationale: short lifetimes work better than trusting revocation to arrive (Liu et al., "An
End-to-End Measurement of Certificate Revocation in the Web's PKI", IMC 2015; Let's Encrypt's 6-day
certificates).

### 3. Recovery code: break-glass with a time delay (D4c)

- `seeker init` shows a recovery code of **at least 128 bits** of randomness, **once**.
- The code can only **start a re-root**: replacing the root keys with new ones. It can't sign
  anything else.
- The re-root takes effect after **72 hours**. During that time any existing root key can cancel
  it, and every owner device and worker shows a warning (`seeker status`, and later the mobile app).
- Precedents: Apple's Account Recovery waiting period; smart-contract wallets with time-locked
  recovery and guardian vetoes.
- **Residual risk:** an attacker who has *both* the recovery code *and* control of the coordinator can
  hide the cancellation from workers during the 72 hours. Roster expiry (7 days) doesn't close this,
  because it's longer than the delay. Owner devices still see the warning directly. The risk is
  accepted because it needs two independent compromises.

### 4. Claiming a coordinator (D4d)

- The **claim string** combines the coordinator's fingerprint with a secret of at least 60 bits. It's
  shown as text and as a QR code on the coordinator's console. Entering it both pins the coordinator
  and proves access to its console.
- An unclaimed coordinator serves **only** the claim endpoint and **expires after 30 minutes**; after
  that it has to be restarted.
- **5 failed attempts** lock it out until a restart. Every attempt is logged.
- Why: Home Assistant's onboarding is first-come, first-served on the LAN, which is the weakness a
  claim code fixes. Plex claim tokens expire after 4 minutes.

### 5. Credential lifetimes (D4e)

- The principle is **"no long-lived *bearer* credentials"**. Invite tokens, claim strings and
  matching codes are short-lived and single-use.
- **Device keys** are identities, not bearer credentials. They're held in hardware where available
  (Secure Enclave, TPM, Android StrongBox), with the OS keychain as fallback.
- Device keys **rotate automatically every 90 days**. A rotation entry is signed by the old key and
  introduces the new one, and it can't change privileges. If a stolen key is used to rotate, the real
  device finds its key rejected and raises an alarm.
- **TLS session keys** are ephemeral.

## Consequences

**Positive**

- A compromised coordinator can't forge joins, and can hide a revocation for at most 7 days.
- Losing every device is recoverable without creating a silent back door.
- Fleet onboarding stays one command per machine. Human members get the stronger, interactive check.

**Negative / costs**

- **Fail closed:** if every owner device stays offline past the expiry, the fleet stops taking new
  jobs. Owners must be warned well ahead.
- A third key type (the freshness key) to manage and explain.
- Recovery takes 72 hours by design.
