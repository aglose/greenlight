//! The four rules of `examples/phases/` and a project rule whose facts come from the XML pass
//! (`PhasesXmlColorTwice`), in one library: for `tests/plugin.rs`, not the benchmark.

#[macro_use]
mod phases;

counted_plugin!("phases-xml-facts", "1.0.0", phases::register_xml_facts);
