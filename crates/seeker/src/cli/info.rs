//! `seeker info`: proves the build links and runs on this machine.

/// Prints the version and a check of the native-code libraries linked into this build.
///
/// Each line calls into the library, so running this on a machine proves the build links and
/// works there, not just that it compiled.
pub fn print_build_info() -> Result<(), rustls::Error> {
    let mut buffer = [0u8; 32];
    rustls::crypto::aws_lc_rs::default_provider()
        .secure_random
        .fill(&mut buffer)
        .map_err(|_| rustls::Error::FailedToGetRandomBytes)?;

    println!("seeker {}", env!("CARGO_PKG_VERSION"));
    println!("  target: {}", env!("SEEKER_TARGET"));
    println!("  tls:    rustls with aws-lc-rs (random source ok)");
    println!("  sqlite: {}", rusqlite::version());
    println!("  zstd:   {}", zstd::zstd_safe::version_string());
    Ok(())
}
