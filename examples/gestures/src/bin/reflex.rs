//! Headless driver: `cargo run -q -p gestures --bin gestures-reflex -- -c "ls; do ...; ls"`
fn main() {
    rustcanvas::cli::run::<gestures::Gestures>()
}
