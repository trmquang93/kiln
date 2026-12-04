//! Headless driver: `cargo run -q -p plugin_demo --bin plugin_demo-reflex -- -c "do Copy; do Paste; host"`
fn main() {
    rustcanvas::cli::run::<plugin_demo::Notes>()
}
