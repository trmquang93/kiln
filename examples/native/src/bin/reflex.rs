//! Headless driver: `cargo run -q -p native_app --bin native_app-reflex -- -c "ls; plugin webview message {\"id\":\"web\",\"data\":{\"tap\":true}}; ls"`
fn main() {
    rustcanvas::cli::run::<native_app::NativeApp>()
}
