# ADR-0013: Signed data: format and checking

- **Status:** Accepted
- **Date:** 2026-12-04
- **Refines:** the version rule in [ADR-0003](0003-starting-workspace-and-crate-split-rules.md),
  section 2

## Context

Several kinds of data are signed: jobs (manifests), results, roster changes and roster renewals
(ADR-0002, ADR-0004, ADR-0005, ADR-0011). Three problems need a shared answer:

- Protobuf encoding isn't canonical, so re-encoding a message can change its bytes and break its
  signature (ADR-0003).
- Code that parses data before checking its signature exposes the parser to anyone who can send
  bytes. Many real vulnerabilities come from this order (Marlinspike, "The Cryptographic Doom
  Principle", 2011).
- A signature made for one kind of item must never be accepted as another kind. For example, a
  signed result must not pass as a roster change.

## Decision

### 1. One envelope for everything signed

```
Envelope { kind, payload: bytes, signatures: [ { key_id, signature } ] }
```

- Each signature covers the `kind` and the exact payload bytes. The bytes are stored and sent
  as-is and never re-encoded. This is the DSSE format used by Sigstore and in-toto.
- `kind` names what the payload is and its version, e.g.
  `application/vnd.seeker.job.v1+protobuf`. Kinds in M1: `job`, `result`, `roster-entry`,
  `roster-renewal`.
- A checker only accepts the kind it expects. Kind strings are never reused for something else.

### 2. Check the signature before reading the data

- `seeker-core` has one function that takes an envelope, the expected kind, the trusted keys and a
  decoder. It checks the signature first and only then decodes the payload.
- It returns a `Verified<T>`. That function is the only way to create one.
- Code that acts on signed data (runtimes, the worker's policy check, result checking in the client)
  only accepts `Verified<T>`. Passing it unchecked data is a compile error.
- `seeker-core` never depends on the protobuf library. The decoder is passed in from
  `seeker-protocol`.

### 3. Versions

- **The gRPC API:** the package is `seeker.v1`, and every call carries a `seeker-protocol` header
  that the server checks. Messages don't each repeat a version field.
- **Signed data:** each payload carries its own version number, and the `kind` names it too.
  Signed data is stored and checked long after the call that delivered it, so it can't rely on a
  request header.

### 4. Built to swap algorithms

- Every key names its algorithm, and the algorithm is taken from the key's roster entry, never from
  the message (ADR-0004).
- Every hash names its algorithm, e.g. `sha256:<hex>` (ADR-0010).
- Signing goes through a `Signer` interface: a software key, the OS keychain, a TPM, or later a
  phone. Callers don't know which.
- A new signature scheme (e.g. post-quantum ML-DSA, FIPS 204) means a new algorithm value and one
  new checker. The envelope and its callers stay the same.

## Consequences

**Positive**

- No parser ever runs on unsigned input from the network.
- One format and one checking path for every kind of signed data.
- Signatures can't be moved between kinds of data.

**Negative / costs**

- Two version mechanisms: a header for the API and a number inside signed data.
- Every new kind of signed data needs its own registered `kind` string.

## References

- Secure Systems Lab, DSSE (Dead Simple Signing Envelope); in-toto; Sigstore.
- M. Marlinspike, "The Cryptographic Doom Principle", 2011.
- T. McLean, "Critical vulnerabilities in JSON Web Token libraries", 2015 (the algorithm taken from
  the message).
