//! Headless driver: `cargo run -q -p native_widget --bin native_widget-reflex -- -c "ls; do Recenter; ls"`
fn main() {
    rustcanvas::cli::run::<native_widget::NativeDemo>()
}
