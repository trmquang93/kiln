//! Headless driver: `cargo run -q -p todo --bin todo-reflex -- -c "ls; do ...; ls"`
fn main() {
    rustcanvas::cli::run::<todo::Todo>()
}
