fn main() {
    match fast_core::data_dir().and_then(|dir| fast_core::recover_settings(&dir)) {
        Ok(r) => println!("{}: {}", r.status, r.detail),
        Err(e) => { eprintln!("Recovery failed: {e}"); std::process::exit(1); }
    }
}
