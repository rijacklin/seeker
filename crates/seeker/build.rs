//! Records the target the binary was built for, so `seeker` can report it.

fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for build scripts");
    println!("cargo:rustc-env=SEEKER_TARGET={target}");
}
