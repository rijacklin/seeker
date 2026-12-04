# ADR-0016: TLS identity and swappable security

- **Status:** Accepted
- **Date:** 2026-12-04
- **Refines:** section 3 of [ADR-0004](0004-root-of-trust-roster-and-enrollment.md)

## Context

ADR-0004 makes a device's TLS identity its device key, presented either as a self-signed certificate
or as a raw public key (RFC 7250), and checked against the roster. Raw public keys are poorly
supported by gRPC libraries, including tonic and Python's grpcio, which the M2 SDK will likely use.

The security methods will improve over time (raw keys, post-quantum algorithms, a relay), and
swapping one in must not mean redesigning the system.

## Decision

### 1. Self-signed certificates in M1

- Each device's TLS certificate is self-signed and wraps its device key. Only the key matters; the
  other certificate fields are ignored.
- Both sides check the other's key against the roster, using a custom rustls verifier. Hostnames
  and IP addresses are never used for trust.
- The coordinator's certificate carries a fixed name, `coordinator.seeker.invalid`, for clients
  that insist on checking a hostname.

### 2. TLS proves who is calling; a separate check decides what they may do

- TLS accepts any caller that proves it holds a valid key.
- Each call then looks up the key in the roster, giving a roster member or "unknown", and calls
  `authorize()` (ADR-0007).
- Unknown keys can only call `Claim` (on an unclaimed coordinator) and `Join`. They need TLS before
  they're in the roster, which is why this check can't happen inside TLS.

### 3. Where security methods can be swapped

| What | Swap point |
|---|---|
| TLS method | One transport module turns a connection into a checked public key. Moving to raw keys, another algorithm or a relay changes only that module. |
| Signing | The `Signer` interface ([ADR-0013](0013-signed-data-format-and-checking.md)) |
| Signature algorithms | Algorithm-named keys; the roster decides which algorithms are allowed (ADR-0004, ADR-0013) |
| Hash algorithms | Algorithm-named hashes (ADR-0010) |
| Encryption of stored data | A `BlobStore` wrapper (ADR-0010) |

## Consequences

**Positive**

- Works with tonic now and Python's grpcio in M2.
- Every security method has one place to change.

**Negative / costs**

- Wrapping keys in certificates is extra code, and the verifier must ignore every certificate field
  except the key.
- A device uses the same key for TLS and for signing. This is safe because TLS 1.3 and the signing
  envelope sign differently prefixed data, but it must stay that way.

## References

- RFC 7250 (raw public keys in TLS); RFC 8446 (TLS 1.3), section 4.4.3.
- rustls: custom certificate verifiers.
- J. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017 (identity = key).
