fn main() {
    // The domain modules build without Tauri (`--no-default-features`).
    if std::env::var_os("CARGO_FEATURE_TAURI_APP").is_some() {
        tauri_build::build();
    }
}
