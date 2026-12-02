fn main() { println!("cargo:rerun-if-env-changed=FASTSUITE_UPDATE_REPO"); println!("cargo:rerun-if-env-changed=FASTSUITE_UPDATE_PUBKEY"); tauri_build::build(); }
