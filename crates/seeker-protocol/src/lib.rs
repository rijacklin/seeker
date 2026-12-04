//! Seeker wire protocol: `.proto` definitions, generated gRPC code, and conversions to and from
//! `seeker-core` types.
//!
//! Signed job manifests are carried as opaque bytes in an envelope and are never re-serialized
//! for verification (ADR-0002, ADR-0003).

#![forbid(unsafe_code)]
