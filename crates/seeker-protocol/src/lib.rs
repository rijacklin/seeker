//! Seeker wire protocol: `.proto` definitions, generated gRPC code, and conversions to and from
//! `seeker-core` types.
//!
//! Signed job manifests are carried as opaque bytes in an envelope and are never re-serialized
//! for verification (ADR-0002, ADR-0003, ADR-0013).

#![forbid(unsafe_code)]

/// Version 1 of the protocol: the `seeker.v1` protobuf package.
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/seeker.v1.rs"));
}

#[cfg(test)]
mod tests {
    use super::v1::{Envelope, Signature};
    use prost::Message;

    #[test]
    fn envelope_keeps_payload_bytes_exactly() {
        // Not valid protobuf on purpose: the envelope must carry any bytes untouched.
        let payload = vec![0xff, 0x00, 0x80, 0x01];
        let envelope = Envelope {
            kind: "application/vnd.seeker.job.v1+protobuf".into(),
            payload: payload.clone(),
            signatures: vec![Signature {
                key_id: vec![1; 32],
                signature: vec![2; 64],
            }],
        };

        let decoded = Envelope::decode(envelope.encode_to_vec().as_slice()).unwrap();

        assert_eq!(decoded.payload, payload);
        assert_eq!(decoded, envelope);
    }
}
