# Admission partition of the custom-rule corpus (gate G2, WP08)

Every concrete rule in the corpus of `CORPUS-INVENTORY.md` (`~/scratch/detekt-custom-corpus`,
46 repositories; the module directories are the 4th tab-separated field of each `SOURCE.txt`),
loaded, lowered to the IR and admitted or refused whole by P-lower. Two partitions:

1. **With the table as it stands on this branch.** `allow::Table::global()` as v0.3.0 ships it
   (P-psi, P-stdlib and P-detekt's rows, the integration's additions): what greenlight runs.
   Admission accepts `Verified` rows only, walking the call graph by name and arity, and a
   member on a receiver lowering does not type needs every row of that name and arity verified.
   It changes by itself as rows are added and verified.
2. **Language only.** `admit::AssumeRows`: every PSI, stdlib and detekt member, constructor and
   default-imported function is assumed present and `Verified`, except the names
   `admit::known_refusal` classifies (type resolution, comment navigation, PSI mutation, regex
   captures, I/O and environment, concurrency, coroutines, reflection, hash order, `try`).
   This is the ceiling the lowering and the language subset allow; the table can only lower it.
   It is a heuristic view (a lower-case name on a library receiver that no project declaration
   has is taken for a member), not a promise that each admitted rule matches detekt.

Each rule is counted once, by its first blocking construct (in the order admission walks the
graph: constructor, then the visitor overrides). A rule refused for `typed` may have other
blockers too. Helper code in another module of the same repository is lowered into the rule's
module (`docs/RULESRC.md` section 15): a listed module that provides no rule set, and a module
the rule module's build script depends on inside the checked root. The corpus keeps the rule
modules only, not the modules their build scripts depend on (VKCOM's `rules/detekt` names
`project(":common")`, which is not in it), so only the first applies here: appKODE's `shared/`,
listed beside `detekt1/` and `detekt2/`. A name imported from another rule module, or from a
module that is not there, is still `unknown-class` / `unknown-member`.

Regenerate (add `GL_PARTITION_LIST=1` for every refusal, one per line):

```
GL_CORPUS=~/scratch/detekt-custom-corpus GL_PARTITION_OUT=tools/rulesrc/CORPUS-PARTITION.md \
  cargo test --test rulesrc_admit corpus_partition -- --ignored
```

then restore this header. Run on 2026-12-11 (v0.3.0, after E4: run-time safety gate, `analyze` and extension-overload refusals narrowed, the getOrNull, TextRange.contains and while-condition rows; re-run after the review fixes (shared-state check, bundled config in `rule_state`, `isPublic` of locals), which change no admission). Re-run on 2026-12-11 for v0.3.1's typed source rules (RULESRC.md section 18): 170 admitted, the same rules as v0.3.0; 13 rules refused `typed` before now pass the Analysis API gate and are refused at their next blocker (`unknown-member`), and the language-only ceiling rises from 199 to 205.

## With the table as it stands on this branch

46 repos, 50 modules, 325 rules: **194 admitted (59.7%)**, 131 refused.

Refusals by kind (each rule counted once, by its first blocking construct):

| kind | rules | example |
|---|---:|---|
| typed | 58 | AChep__keyguard-app: `KaCallInfo.successfulFunctionCallOrNull(…)` (typed) at detektRules/src/main/kotlin/com/artemchep/keyguard/detekt/AndroidIncompatibleListOperation.kt:70:52 via visitCallExpression > checkOperation |
| nested-visitor | 29 | appKODE__detekt-rules-compose: `object : visitor` (nested-visitor) at shared/src/main/kotlin/ru/kode/detekt/rule/compose/shared/analyzer/ConditionCouldBeLiftedAnalyzer.kt:71:7 via visitNamedFunction > analyze |
| unknown-member | 12 | Faire__faire-detekt-rules: `empty` (unknown-member:empty) at src/main/kotlin/com/faire/detekt/rules/DoNotUseDirectReceiverReferenceInsideWith.kt:15:75 |
| comment-navigation | 8 | DataDog__dd-sdk-android: `override fun visitComment` (comment-navigation) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/TodoWithoutTask.kt:50:18 |
| provider | 5 | SkyHanniStudios__SkyHanni: `ConcurrentHashMap (concurrency)` (provider) at detekt/src/main/kotlin/repo/RepoPatternContext.kt:9:25 via RepoRuleSetProvider > instance > RepoPatternContext() |
| io-env | 3 | DataDog__dd-sdk-android: `File` (io-env) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/pyramid/ApiSurface.kt:37:9 |
| psi-mutation | 3 | oss-review-toolkit__ort: `AutoCorrectable` (psi-mutation) at detekt-rules/src/main/kotlin/OrtImportOrder.kt:46:79 |
| syntax | 3 | ProtonVPN__android-app: `*INJECT_SCOPE_ANNOTATIONS` (syntax:spread argument) at detekt-custom-rules/src/main/java/com/protonvpn/detektcustomrules/MissingInjectScope.kt:49:44 |
| try-catch | 3 | Ivy-Apps__detekt-explicit: `try { … }` (try-catch) at src/main/kotlin/com/github/ivy/explicit/util/Message.kt:17:26 via visitClass > failureMessage > functionSignature |
| reflection | 2 | airbnb__viaduct: `member::class` (reflection) at build-logic/common/src/main/kotlin/detekt/ApiAnnotationConflictRule.kt:41:67 via visitClassOrObject > reportConflict |
| unknown-hook | 2 | DataDog__dd-sdk-android: `override fun visitResolvedFunctionCall` (unknown-hook:visitResolvedFunctionCall) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/UnsafeThirdPartyFunctionCall.kt:86:18 |
| hash-order | 1 | garfiec__Librechat-Mobile: `HashMap` (hash-order) at detekt-rules/src/main/kotlin/com/garfiec/librechat/detekt/AccountScopedDaoRule.kt:166:33 |
| regex-captures | 1 | torlando-tech__columba: `MatchResult.groupValues` (regex-captures) at detekt-rules/src/main/kotlin/network/columba/app/detekt/rules/FabClearanceRule.kt:107:17 via visitCallExpression > hasClearance |
| static-dispatch | 1 | hbmartin__hbmartin-detekt-rules: `children` (static-dispatch) at src/main/kotlin/me/haroldmartin/detektrules/NoCallbacksInFunctions.kt:85:34 via visitNamedFunction > get functionTypeParameters > get functionTypeParameters |

Top refusal reasons (kind with its detail):

| reason | rules |
|---|---:|
| `typed` | 58 |
| `nested-visitor` | 29 |
| `comment-navigation` | 8 |
| `provider` | 5 |
| `io-env` | 3 |
| `psi-mutation` | 3 |
| `try-catch` | 3 |
| `reflection` | 2 |
| `syntax:inner class` | 2 |
| `unknown-hook:visitResolvedFunctionCall` | 2 |
| `hash-order` | 1 |
| `regex-captures` | 1 |
| `static-dispatch` | 1 |
| `syntax:spread argument` | 1 |
| `unknown-member:Entity.Companion` | 1 |
| `unknown-member:KtPsiSourceFileLinesMapping` | 1 |
| `unknown-member:KtTokens.PUBLIC_KEYWORD` | 1 |
| `unknown-member:ThresholdedCodeSmell()` | 1 |
| `unknown-member:absolutePath` | 1 |
| `unknown-member:append` | 1 |
| `unknown-member:argumentIndex` | 1 |
| `unknown-member:empty` | 1 |
| `unknown-member:getOwner` | 1 |
| `unknown-member:isTestMethod` | 1 |
| `unknown-member:shiftLeft` | 1 |
| `unknown-member:startsWith` | 1 |

By repo:

| repo | modules | rules | admitted |
|---|---:|---:|---:|
| AChep__keyguard-app | 1 | 5 | 2 |
| Certora__CertoraProver | 1 | 7 | 0 |
| DataDog__dd-sdk-android | 1 | 11 | 2 |
| DavidVentura__offline-translator | 1 | 1 | 1 |
| Faire__faire-detekt-rules | 1 | 36 | 27 |
| Ivy-Apps__detekt-explicit | 1 | 5 | 3 |
| MartinStyk__apk-analyzer | 1 | 20 | 18 |
| MateriiApps__Gloom | 1 | 1 | 0 |
| PrimalHQ__primal-android-app | 1 | 2 | 2 |
| ProtonMail__android-mail | 1 | 1 | 1 |
| ProtonVPN__android-app | 1 | 1 | 0 |
| RBusarow__Dispatch | 1 | 2 | 0 |
| RevenueCat__purchases-android | 1 | 3 | 3 |
| SkyHanniStudios__SkyHanni | 1 | 19 | 9 |
| UnitTestBot__usvm | 1 | 2 | 2 |
| VKCOM__vkid-android-sdk | 1 | 3 | 1 |
| VKCOM__vkompose | 1 | 2 | 0 |
| airbnb__viaduct | 1 | 4 | 1 |
| airwallex__airwallex-payment-android | 1 | 1 | 1 |
| anthropics__anthropic-sdk-java | 1 | 20 | 13 |
| appKODE__detekt-rules-compose | 3 | 34 | 0 |
| aws__aws-toolkit-jetbrains | 1 | 4 | 3 |
| bitwarden__android | 1 | 1 | 1 |
| cashapp__misk | 1 | 1 | 0 |
| corda__corda | 1 | 1 | 1 |
| detekt__detekt-custom-rule-template | 1 | 1 | 1 |
| divkit__divkit | 2 | 2 | 1 |
| element-hq__element-x-android | 1 | 2 | 2 |
| garfiec__Librechat-Mobile | 1 | 4 | 3 |
| getknit__knit | 1 | 2 | 2 |
| greenart7c3__Amber | 1 | 1 | 0 |
| hbmartin__hbmartin-detekt-rules | 1 | 15 | 7 |
| inovait__kotlinova | 1 | 1 | 0 |
| jonapoul__aktual | 1 | 5 | 3 |
| kakao__prevue | 1 | 12 | 4 |
| livekit__client-sdk-android | 1 | 1 | 1 |
| mapbox__mapbox-search-android | 1 | 1 | 1 |
| mozilla-firefox__firefox | 2 | 13 | 12 |
| oss-review-toolkit__ort | 1 | 4 | 0 |
| proto-at-block__bitkey | 1 | 6 | 6 |
| santimattius__structured-coroutines | 1 | 41 | 38 |
| tangem__tangem-app-android | 1 | 1 | 1 |
| torlando-tech__columba | 1 | 12 | 10 |
| typesafegithub__github-workflows-kt | 1 | 1 | 1 |
| woocommerce__woocommerce-android | 1 | 11 | 10 |
| xebia-functional__xef | 1 | 2 | 0 |

## Language only: every PSI, stdlib and detekt row assumed present and verified

46 repos, 50 modules, 325 rules: **205 admitted (63.1%)**, 120 refused.

Refusals by kind (each rule counted once, by its first blocking construct):

| kind | rules | example |
|---|---:|---|
| typed | 53 | AChep__keyguard-app: `KaSession.resolveToCall(…)` (typed) at detektRules/src/main/kotlin/com/artemchep/keyguard/detekt/AndroidIncompatibleListOperation.kt:70:35 via visitCallExpression > checkOperation |
| nested-visitor | 29 | appKODE__detekt-rules-compose: `object : visitor` (nested-visitor) at shared/src/main/kotlin/ru/kode/detekt/rule/compose/shared/analyzer/ConditionCouldBeLiftedAnalyzer.kt:71:7 via visitNamedFunction > analyze |
| comment-navigation | 9 | DataDog__dd-sdk-android: `override fun visitComment` (comment-navigation) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/TodoWithoutTask.kt:50:18 |
| io-env | 5 | DataDog__dd-sdk-android: `File` (io-env) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/pyramid/ApiSurface.kt:37:9 |
| provider | 5 | SkyHanniStudios__SkyHanni: `ConcurrentHashMap (concurrency)` (provider) at detekt/src/main/kotlin/repo/RepoPatternContext.kt:9:25 via RepoRuleSetProvider > instance > RepoPatternContext() |
| reflection | 3 | airbnb__viaduct: `this::class` (reflection) at build-logic/common/src/main/kotlin/detekt/ApiStabilityAnnotationRequiredRule.kt:188:93 via visitDeclaration > renderName |
| syntax | 3 | ProtonVPN__android-app: `*INJECT_SCOPE_ANNOTATIONS` (syntax:spread argument) at detekt-custom-rules/src/main/java/com/protonvpn/detektcustomrules/MissingInjectScope.kt:49:44 |
| try-catch | 3 | Ivy-Apps__detekt-explicit: `try { … }` (try-catch) at src/main/kotlin/com/github/ivy/explicit/util/Message.kt:17:26 via visitClass > failureMessage > functionSignature |
| psi-mutation | 2 | oss-review-toolkit__ort: `AutoCorrectable` (psi-mutation) at detekt-rules/src/main/kotlin/OrtImportOrder.kt:46:79 |
| regex-captures | 2 | DataDog__dd-sdk-android: `groupValues` (regex-captures) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/InvalidStringFormat.kt:191:36 via visitCallExpression > checkFormat > checkSpecifiers |
| unknown-hook | 2 | DataDog__dd-sdk-android: `override fun visitResolvedFunctionCall` (unknown-hook:visitResolvedFunctionCall) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/UnsafeThirdPartyFunctionCall.kt:86:18 |
| hash-order | 1 | garfiec__Librechat-Mobile: `HashMap` (hash-order) at detekt-rules/src/main/kotlin/com/garfiec/librechat/detekt/AccountScopedDaoRule.kt:166:33 |
| static-dispatch | 1 | DataDog__dd-sdk-android: `.isPrivate(…)` (static-dispatch) at tools/detekt/src/main/kotlin/com/datadog/tools/detekt/rules/sdk/PackageNameVisibility.kt:49:42 |
| unknown-class | 1 | cashapp__misk: `JvmOverloads` (unknown-class:JvmOverloads) at detektive/src/main/kotlin/cash/detektive/javacompat/AnnotatePublicApisWithJvmOverloads.kt:76:79 via visitNamedFunction > checkElement |
| unknown-member | 1 | hbmartin__hbmartin-detekt-rules: `parameters` (unknown-member:parameters) at src/main/kotlin/me/haroldmartin/detektrules/NoCallbacksInFunctions.kt:82:39 via visitNamedFunction > get functionTypeParameters |

Top refusal reasons (kind with its detail):

| reason | rules |
|---|---:|
| `typed` | 53 |
| `nested-visitor` | 29 |
| `comment-navigation` | 9 |
| `io-env` | 5 |
| `provider` | 5 |
| `reflection` | 3 |
| `try-catch` | 3 |
| `psi-mutation` | 2 |
| `regex-captures` | 2 |
| `syntax:inner class` | 2 |
| `unknown-hook:visitResolvedFunctionCall` | 2 |
| `hash-order` | 1 |
| `static-dispatch` | 1 |
| `syntax:spread argument` | 1 |
| `unknown-class:JvmOverloads` | 1 |
| `unknown-member:parameters` | 1 |

By repo:

| repo | modules | rules | admitted |
|---|---:|---:|---:|
| AChep__keyguard-app | 1 | 5 | 2 |
| Certora__CertoraProver | 1 | 7 | 0 |
| DataDog__dd-sdk-android | 1 | 11 | 4 |
| DavidVentura__offline-translator | 1 | 1 | 1 |
| Faire__faire-detekt-rules | 1 | 36 | 28 |
| Ivy-Apps__detekt-explicit | 1 | 5 | 3 |
| MartinStyk__apk-analyzer | 1 | 20 | 19 |
| MateriiApps__Gloom | 1 | 1 | 1 |
| PrimalHQ__primal-android-app | 1 | 2 | 2 |
| ProtonMail__android-mail | 1 | 1 | 1 |
| ProtonVPN__android-app | 1 | 1 | 0 |
| RBusarow__Dispatch | 1 | 2 | 0 |
| RevenueCat__purchases-android | 1 | 3 | 3 |
| SkyHanniStudios__SkyHanni | 1 | 19 | 9 |
| UnitTestBot__usvm | 1 | 2 | 2 |
| VKCOM__vkid-android-sdk | 1 | 3 | 3 |
| VKCOM__vkompose | 1 | 2 | 0 |
| airbnb__viaduct | 1 | 4 | 1 |
| airwallex__airwallex-payment-android | 1 | 1 | 1 |
| anthropics__anthropic-sdk-java | 1 | 20 | 13 |
| appKODE__detekt-rules-compose | 3 | 34 | 0 |
| aws__aws-toolkit-jetbrains | 1 | 4 | 3 |
| bitwarden__android | 1 | 1 | 1 |
| cashapp__misk | 1 | 1 | 0 |
| corda__corda | 1 | 1 | 1 |
| detekt__detekt-custom-rule-template | 1 | 1 | 1 |
| divkit__divkit | 2 | 2 | 1 |
| element-hq__element-x-android | 1 | 2 | 2 |
| garfiec__Librechat-Mobile | 1 | 4 | 3 |
| getknit__knit | 1 | 2 | 2 |
| greenart7c3__Amber | 1 | 1 | 0 |
| hbmartin__hbmartin-detekt-rules | 1 | 15 | 7 |
| inovait__kotlinova | 1 | 1 | 0 |
| jonapoul__aktual | 1 | 5 | 3 |
| kakao__prevue | 1 | 12 | 6 |
| livekit__client-sdk-android | 1 | 1 | 1 |
| mapbox__mapbox-search-android | 1 | 1 | 1 |
| mozilla-firefox__firefox | 2 | 13 | 13 |
| oss-review-toolkit__ort | 1 | 4 | 0 |
| proto-at-block__bitkey | 1 | 6 | 6 |
| santimattius__structured-coroutines | 1 | 41 | 38 |
| tangem__tangem-app-android | 1 | 1 | 1 |
| torlando-tech__columba | 1 | 12 | 10 |
| typesafegithub__github-workflows-kt | 1 | 1 | 1 |
| woocommerce__woocommerce-android | 1 | 11 | 10 |
| xebia-functional__xef | 1 | 2 | 1 |

