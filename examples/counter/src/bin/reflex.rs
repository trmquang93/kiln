//! Headless driver: `cargo run -q -p counter --bin counter-reflex -- -c "ls; do ...; ls"`
fn main() {
    kiln::cli::run::<counter::Counter>()
}
