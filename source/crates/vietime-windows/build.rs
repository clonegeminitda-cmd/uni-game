fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_os == "windows" && target_env == "gnu" {
        // Explicitly stamp PE header OS & Subsystem version = 6.1 (Windows 7 SP1)
        println!("cargo:rustc-link-arg=-Wl,--major-os-version,6");
        println!("cargo:rustc-link-arg=-Wl,--minor-os-version,1");
        println!("cargo:rustc-link-arg=-Wl,--major-subsystem-version,6");
        println!("cargo:rustc-link-arg=-Wl,--minor-subsystem-version,1");
    }
}
