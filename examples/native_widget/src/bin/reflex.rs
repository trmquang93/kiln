//! Headless driver: `cargo run -q -p native_widget --bin native_widget-reflex -- -c "ls; do Recenter; ls"`
fn main() {
    kiln::cli::run::<native_widget::NativeDemo>()
}
