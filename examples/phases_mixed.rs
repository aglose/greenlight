//! Issue #191 benchmark plugin: all four rules of `examples/phases/` in one library. See `bench/plugin-phases.sh`.

#[macro_use]
mod phases;

counted_plugin!("phases-mixed", "1.0.0", phases::register_all);
