//! Issue #191 benchmark plugin: only the project rule of `examples/phases/`. See `bench/plugin-phases.sh`.

#[macro_use]
mod phases;

counted_plugin!("phases-project", "1.0.0", phases::register_project);
