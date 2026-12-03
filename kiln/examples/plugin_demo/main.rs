//! Headless driver for the plugin demo: `cargo run -q -p kiln --example plugin_demo -- -c "do Copy; host"`.
mod app;

fn main() {
    kiln::cli::run::<app::Notes>()
}
