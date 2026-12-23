//! greenlight with the converted rules in it. `RULES=<module key>` turns one module's rules on.
#![allow(unused, clippy::all)]
mod kt;
mod rules;

fn main() {
    let module = std::env::var("RULES").unwrap_or_default();
    std::process::exit(greenlight::cli::run_with(std::env::args().collect::<Vec<_>>(), move |r| rules::register(r, &module)));
}
