//! Headless driver for any app: `fn main() { rustcanvas::cli::run::<MyApp>() }` in `src/bin/reflex.rs`.
//!
//! ```text
//! cargo run -q --bin reflex -- -c "ls; do Tab:Settings; tap 200 400; ls"
//! ```
//!
//! Options: --size WxH (default 393x852), --insets T,L,B,R (default 59,0,34,0), --data-dir DIR, --fonts DIR (for `screenshot`),
//! -c "a; b", -f FILE; otherwise commands are read from stdin. Commands: see `agent::HELP`.
use crate::app::App;
use crate::geom::Insets;
use crate::runtime::Runtime;
use std::io::BufRead;

pub fn run<A: App>() {
    let mut size = (393.0f32, 852.0f32);
    let mut insets = Insets {
        top: 59.0,
        left: 0.0,
        bottom: 34.0,
        right: 0.0,
    };
    let (mut data_dir, mut script) = (String::new(), None::<Vec<String>>);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .unwrap_or_else(|| die(&format!("{arg} needs a value")))
        };
        match arg.as_str() {
            "--size" => {
                let v = value();
                let (w, h) = v.split_once('x').unwrap_or_else(|| die("--size WxH"));
                size = (num(w), num(h));
            }
            "--insets" => {
                let n: Vec<f32> = value().split(',').map(num).collect();
                if n.len() != 4 {
                    die("--insets T,L,B,R");
                }
                insets = Insets {
                    top: n[0],
                    left: n[1],
                    bottom: n[2],
                    right: n[3],
                };
            }
            "--data-dir" => data_dir = value(),
            // Font folder for `screenshot` (default: <app crate>/assets/fonts); see render::Fonts::for_project.
            "--fonts" => std::env::set_var("RUSTCANVAS_FONTS", value()),
            "-c" => script = Some(crate::agent::split_commands(&value())),
            "-f" => {
                script = Some(crate::agent::split_commands(
                    &std::fs::read_to_string(value()).unwrap_or_else(|e| die(&e.to_string())),
                ))
            }
            "-h" | "--help" => return println!("{}", crate::agent::HELP),
            other => die(&format!("unknown option {other} (try --help)")),
        }
    }
    let mut rt = Runtime::<A>::new(&data_dir);
    rt.resize(size.0, size.1, insets);
    rt.settle();
    let mut run = |l: &str| {
        if matches!(l.trim(), "quit" | "exit") {
            std::process::exit(0);
        }
        let out = rt.run_command(l);
        if !out.is_empty() {
            println!("{out}");
        }
    };
    match script {
        Some(lines) => lines.iter().for_each(|l| run(l)),
        None => std::io::stdin()
            .lock()
            .lines()
            .map_while(Result::ok)
            .for_each(|l| run(&l)),
    }
}

fn num(s: &str) -> f32 {
    s.trim()
        .parse()
        .unwrap_or_else(|_| die(&format!("not a number: {s}")))
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(2)
}
