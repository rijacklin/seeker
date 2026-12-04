# ADR-0010: Storage drivers and MVP data security

- **Status:** Accepted
- **Date:** 2026-12-04

## Context

The coordinator stores two kinds of data: **metadata** (jobs, tasks, attempts, workers, roster) and
**artifacts** (inputs, results, later checkpoints and model weights). The vision calls for swappable
drivers with embedded defaults (principle 4). For the MVP, the owner wants minimal data-security
work, as long as the API lets security become a first-class concern over time without breaking
changes.

## Decision

### 1. Metadata: the `Store` trait

- Built from **domain operations**, each atomic: `claim_task`, `renew_leases`, `complete`, and so on.
  **Not** generic queue operations, which tend to degrade to the lowest common denominator of the
  backends.
- **Default: embedded SQLite.** Postgres and BullMQ/Redis become optional scale-out drivers later
  (ADR-0003 says when to split them into a crate).

### 2. Artifacts: the `BlobStore` trait

- **Content-addressed:** put, get, has by digest.
- **Digests carry their algorithm**, in the OCI style `sha256:<hex>`, so another algorithm (e.g.
  BLAKE3) can be added later without breaking anything.
- **Default: the local filesystem** on the coordinator. Workers keep a cache keyed by digest, so
  large inputs are downloaded once per machine.

### 3. Artifact references are ready for encryption

Every artifact reference carries:

- the digest
- the size
- the media type
- an **`encryption`** field, which is **empty in the MVP**

### 4. MVP security posture for data

- **Fully in force:** mTLS on every connection, signed manifests, signed results, and the roster
  (ADR-0002, ADR-0004, ADR-0005).
- **Not in the MVP:** artifacts are **stored as plaintext** on the coordinator and in worker caches.
- This is an **explicit MVP exception** to principle 7 ("no plaintext ever"), which in the MVP holds
  only on the wire. **It must be closed before 1.0.**

### 5. How security gets added without breaking the API

- **Encryption at rest:** a `BlobStore` wrapper that encrypts, plus a key-provider trait. Existing
  drivers stay unchanged.
- **Result confidentiality:** workers encrypt results with HPKE (RFC 9180) to the submitter or to
  every namespace member. The roster already provides their keys.
- **Input confidentiality against the coordinator:** later, as ADR-0004 says.

## Consequences

**Positive**

- The MVP stays small, and every security addition is a new layer, never a rewrite.
- Content addressing gives deduplication, caching and integrity checks for free.

**Negative / costs**

- A stolen coordinator disk or a leaked backup exposes MVP artifacts.
- The `encryption` field and digest algorithm tags are unused complexity until they're needed.
