//! Written by `greenlight convert`: the Kotlin each rule was converted from, and the Rust it is.
use greenlight::api::psi::prelude::hash;
type Files = &'static [(&'static str, u64)];
pub const RUN_CATCHING_MISUSE: Files = &[("tools/detekt-rules/src/main/kotlin/com/example/detektrules/NoRunCatching.kt", 0xc98c5cfe1fd64bc8), ("greenlight-rules/src/rules/no_run_catching.rs", hash(include_bytes!("rules/no_run_catching.rs")))];
pub const NO_BLOCKING_SLEEP: Files = &[("tools/detekt-rules/src/main/kotlin/com/example/detektrules/NoBlockingSleep.kt", 0xe74c068f74c070a5), ("greenlight-rules/src/rules/no_blocking_sleep.rs", hash(include_bytes!("rules/no_blocking_sleep.rs")))];
pub const NO_FORBIDDEN_IMPORT: Files = &[("tools/detekt-rules/src/main/kotlin/com/example/detektrules/NoForbiddenImport.kt", 0x9eaaf02a6e375ab0), ("greenlight-rules/src/rules/no_forbidden_import.rs", hash(include_bytes!("rules/no_forbidden_import.rs")))];
pub const ROUTE_FORMAT: Files = &[("tools/detekt-rules/src/main/kotlin/com/example/detektrules/RouteFormat.kt", 0x251dd44e126bf9c3), ("greenlight-rules/src/rules/route_format.rs", hash(include_bytes!("rules/route_format.rs")))];
