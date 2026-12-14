//! Issue #191 benchmark plugin: only the kotlin rule of `examples/phases/`. See `bench/plugin-phases.sh`.

#[macro_use]
mod phases;

counted_plugin!("phases-kotlin", "1.0.0", phases::register_kotlin);
