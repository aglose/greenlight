#!/usr/bin/env python3
"""What `greenlight convert` would write: src/made_from.rs, each rule's Kotlin files with their hashes. stamp.py PROJECT [RULE...]"""
import sys,os,re
P=sys.argv[1]; only=sys.argv[2:]
K='tools/detekt-rules/src/main/kotlin/com/example/detektrules/'
R={'RUN_CATCHING_MISUSE':('NoRunCatching','no_run_catching'),'NO_BLOCKING_SLEEP':('NoBlockingSleep','no_blocking_sleep'),'NO_FORBIDDEN_IMPORT':('NoForbiddenImport','no_forbidden_import'),'ROUTE_FORMAT':('RouteFormat','route_format')}
def h(b):
    v=0xcbf29ce484222325
    for c in b:
        if c!=13: v=((v^c)*0x100000001b3)&(2**64-1)
    return v
out=P+'/greenlight-rules/src/made_from.rs'
old=dict(re.findall(r'pub const (\w+)[^{]*?\("[^"]*", (0x\w+)\)',open(out).read())) if os.path.exists(out) else {}
s='//! Written by `greenlight convert`: the Kotlin each rule was converted from, and the Rust it is.\nuse greenlight::api::psi::prelude::hash;\ntype Files = &\'static [(&\'static str, u64)];\n'
for c,(k,r) in R.items():
    v=old[c] if only and c not in only else hex(h(open(f'{P}/{K}{k}.kt','rb').read()))
    s+=f'pub const {c}: Files = &[("{K}{k}.kt", {v}), ("greenlight-rules/src/rules/{r}.rs", hash(include_bytes!("rules/{r}.rs")))];\n'
open(out,'w').write(s)
