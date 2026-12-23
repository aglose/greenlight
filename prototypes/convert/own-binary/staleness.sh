#!/bin/bash
# staleness.sh BIN SAMPLE: what the project's own binary does when the Kotlin, the Rust or the configuration
# changes. BIN is the binary built from SAMPLE/greenlight-rules.
B=$(realpath "$1"); W=$(mktemp -d)/p; P=$(realpath "$2"); K=tools/detekt-rules/src/main/kotlin/com/example/detektrules
fresh(){ cd /; rm -rf $W; cp -r $P $W; rm -rf $W/greenlight-rules/target; cd $W; printf "package com.acme.app\n\nimport java.util.Date\n\nval newRoute = \"route:profile/userId\"\nfun nap() { Thread.sleep(5) }\n" > app/src/main/kotlin/com/acme/app/NewRoute.kt; }
show(){ $B check . --only-set AcmeRules --exclude 'greenlight-rules/**' >o 2>e; rc=$?
  echo "== $1: exit $rc; $(grep -oE '\[[A-Za-z]+\]$' o | sort | uniq -c | tr -s ' \n' ' ')"; grep -hE "Rust|own-rules" e | cut -c1-420 | sed 's/^greenlight: /      /'
  $B rules --sources . 2>/dev/null | awk '/runs/ {printf "      %s=%s", $2, ($0 ~ /provides it/ ? "Rust" : "Kotlin")} END {print ""}'; }
fresh; show "1 unchanged"
fresh; echo "// touched" >> $K/NoForbiddenImport.kt; show "2 NoForbiddenImport.kt gets a comment"
fresh; sed -i 's/Do not import \$path/Never import $path/' $K/NoForbiddenImport.kt; show "3 NoForbiddenImport.kt behaves differently"; grep Never o
fresh; echo "// touched" >> $K/RouteFormat.kt; show "4 RouteFormat.kt gets a comment"
fresh; echo "// touched" >> $K/AcmeRuleSetProvider.kt; show "5 a file no rule body reaches (provider) changes"
fresh; echo "// touched" >> greenlight-rules/src/rules/no_blocking_sleep.rs; show "6 Rust of NoBlockingSleep edited, binary not rebuilt"
fresh; echo "// touched" >> greenlight-rules/src/rules/route_format.rs; show "7 Rust of RouteFormat edited, binary not rebuilt"
fresh; rm $K/RouteFormat.kt; sed -i '/::RouteFormat/d' $K/AcmeRuleSetProvider.kt; show "8 RouteFormat.kt deleted without a new binary"
fresh; echo "// touched" >> $K/RouteFormat.kt; python3 - <<'P'
s=open('config/detekt/detekt.yml').read(); s=s.replace('  RouteFormat:\n    active: true','  RouteFormat:\n    active: false'); open('config/detekt/detekt.yml','w').write(s)
P
show "9 RouteFormat.kt changed, rule off"
fresh; sed -i '/^own-rules/d' greenlight.toml; show "10 own-rules does not name RouteFormat"
fresh; sed -i 's/^own-rules = .*/own-rules = ["AcmeRules:RouteFormat", "AcmeRules:LaterRule"]/' greenlight.toml; show "11 own-rules names a rule newer than the binary"
fresh; sed -i 's/^rule-sources = .*/&\nrule-sources-off = ["NoBlockingSleep"]/' greenlight.toml; show "12 rule-sources-off NoBlockingSleep"
fresh; sed -i 's/$/\r/' $K/*.kt greenlight-rules/src/rules/*.rs; show "13 checked out with CRLF"
fresh; sed -i 's/^rule-sources = .*/&\nrequire-rule-sources = true\nrule-sources-off = ["ExposedMutableState"]/' greenlight.toml; show "14 require-rule-sources"
