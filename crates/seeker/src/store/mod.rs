//! `Store` driver implementations. SQLite is the default. Split into `seeker-store` with feature
//! flags when a second driver arrives (ADR-0003).

mod sqlite;
