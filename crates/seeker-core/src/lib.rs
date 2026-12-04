//! The Seeker core layer (ADR-0001): jobs, tasks, attempts, state machines, requirement matching,
//! manifest signing and verification, and the extension interfaces (`JobType`, `Runtime`, `Store`).
//!
//! This crate is pure: no async runtime, network, filesystem or gRPC code. Everything that
//! performs I/O lives in the `seeker` binary crate. See ADR-0003.

#![forbid(unsafe_code)]
