//! Headless driver: `cargo run -q -p todo --bin todo-reflex -- -c "ls; do ...; ls"`
fn main() {
    kiln::cli::run::<todo::Todo>()
}
