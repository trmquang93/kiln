//! Headless driver: `cargo run -q -p sprites --bin sprites-reflex -- -c "ls; do Spin; screenshot /tmp/s.png"`
fn main() {
    rustcanvas::cli::run::<sprites::Sprites>()
}
