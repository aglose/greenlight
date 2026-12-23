# Data behind `docs/CONVERT-PLAN.md`

Status: a record of what was measured on 2026-12-23, so that packages A2 and A4 can start from it. Nothing reads this file.

## 1. Members to support for A4, in order

**From the published rule sets.** The first blocker of each of the 535 refused rules, for causes that stop
at least three. Only the first blocker is known, so lifting one can reveal another.

typed 120, `Config.ACTIVE_KEY` 56, class delegation (`by`) 48, `config(default) { ... }` for detekt 1.x 33,
inner class 10, `hasCommentInside` 10, `arguments` 10, comment navigation 10, I/O and environment 9,
`valuesWithReason` 8, extension call without a receiver 8, `valueOrNull` 8, hash order 7,
`ThresholdedCodeSmell()` 6, `getReceiverExpression` 6, `thrownExpression` 6, `forEachDescendantOfType` 6,
`isOverride` 6, nested visitor 10, PSI mutation 6, `nameAsSafeName` 5, `pathGlobToRegex` 5, `body` 4,
`getProperties` 4, `PsiElement.getChildrenOfType` 4, `Name.isSpecial` 4, `configWithFallback` 3, `ArrayDeque` 3,
static dispatch 3, `getReferencedNameElementType` 3, `isMainFunction` 3, `startOffsetInParent` 3, `safeAs` 3,
local extension function 3, `isCalling` 3, `isOperator` 3, `FunctionMatcher` 3, `nameAsName` 3.

Behind `Config.ACTIVE_KEY`: `KtStringTemplateExpression.hasInterpolation()`, and `issue` read in an abstract base
class.

**From the corpus.** The 40 rows of the table in section 4, in the order that admits most rules per row, once
the receiver of `val x = C(...)` and `by lazy { C(...) }` is resolved. The first 22 give 24 rules.

1. `typeArgumentList`, `safeDeparenthesize`; `annotationEntries`, `receiverTypeReference`,
   `returnTypeReference`; `Entity.Companion`, `from`, `arguments`; `functions`; `PsiTreeUtil.findChildOfType`;
   `getValueArgumentsInParentheses`; `chars`, `node`; `asSingleFqName`; `body`; `getOwner`; `getLabelName`;
   `isOverride`; `config`; `virtualFile`, `path`; `containingNonLocalDeclaration`.
2. `ThresholdedCodeSmell()`; `unescapedValue`; `identifierName`; `argumentIndex`; `empty`; `alias`;
   `PsiElement.getChildrenOfType`; `nameAsSafeName`, `elementType`, `KtNodeTypes.FLOAT_CONSTANT`; `expression`,
   `subjectVariable`; `useSiteTarget`, `getAnnotationUseSiteTarget`, `renderName`, `property`; `isTestMethod`,
   `Name.isSpecial`.

## 2. detekt 1.23.8 against 2.0.0-alpha.7, for A2

The differences by name between the two releases' default configurations. Which new option replaces which
still has to be checked against detekt.

**Renamed options (16 rules).** A new option without an old counterpart is listed too.

| Rule | 1.23.8 option | 2.0.0-alpha.7 option |
|---|---|---|
| AbsentOrWrongFileLicense | `licenseTemplateFile` | `licenseTemplate` |
| CognitiveComplexMethod | `threshold` | `allowedComplexity` |
| ComplexCondition | `threshold` | `allowedConditions` |
| ComplexInterface | `threshold` | `allowedDefinitions` |
| CouldBeSequence | `threshold` | `allowedOperations` |
| CyclomaticComplexMethod | `threshold` | `allowedComplexity`, `ignoreLocalFunctions` |
| ForbiddenImport | `forbiddenPatterns`, `imports` | `allowedImports`, `forbiddenImports` |
| LargeClass | `threshold` | `allowedLines` |
| LongMethod | `threshold` | `allowedLines` |
| LongParameterList | `constructorThreshold`, `functionThreshold` | `allowedConstructorParameters`, `allowedFunctionParameters` |
| MethodOverloading | `threshold` | `allowedOverloads` |
| NamedArguments | `threshold` | `allowedArguments`, `ignoreMethods` |
| NestedBlockDepth | `threshold` | `allowedDepth` |
| NestedScopeFunctions | `threshold` | `allowedDepth` |
| StringLiteralDuplication | `excludeStringsWithLessThan5Characters`, `threshold` | `allowedDuplications`, `allowedWithLengthLessThan` |
| TooManyFunctions | `thresholdInClasses`, `thresholdInEnums`, `thresholdInFiles`, `thresholdInInterfaces`, `thresholdInObjects` | `allowedFunctionsPerClass`, `allowedFunctionsPerEnum`, `allowedFunctionsPerFile`, `allowedFunctionsPerInterface`, `allowedFunctionsPerObject`, `ignoreInternal` |

**Moved to another rule set (29 rules).**

- `complexity` to `standard-library`: NestedScopeFunctions, ReplaceSafeCallChainWithRun
- `performance` to `standard-library`: ArrayPrimitive, CouldBeSequence, ForEachOnRange
- `potential-bugs` to `standard-library`: DontDowncastCollectionTypes, DoubleMutabilityForCollection, IteratorHasNextCallsNextMethod, IteratorNotThrowingNoSuchElementException, MapGetWithNotNullAssertionOperator
- `style` to `standard-library`: AlsoCouldBeApply, MultilineRawStringIndentation, RedundantHigherOrderMapUsage, TrimMultilineRawString, UnnecessaryApply, UnnecessaryFilter, UnnecessaryLet, UseAnyOrNoneInsteadOfFind, UseCheckNotNull, UseCheckOrError, UseEmptyCounterpart, UseIfEmptyOrIfBlank, UseIsNullOrEmpty, UseLet, UseOrEmpty, UseRequire, UseRequireNotNull, UseSumOfInsteadOfFlatMapSize, UselessCallOnNotNull

**Gone in 2.0.0-alpha.7 (14 rules).** The 1.23.8 rule set is in brackets.

CommentOverPrivateFunction (`comments`), CommentOverPrivateProperty (`comments`), EmptyKtFile (`empty-blocks`), FunctionMaxLength (`naming`), FunctionMinLength (`naming`), MayBeConst (`style`), PreferToOverPairSyntax (`style`), RedundantVisibilityModifierRule (`style`), SpacingBetweenPackageAndImports (`style`), UnnecessaryAbstractClass (`style`), UnnecessaryAnnotationUseSiteTarget (`style`), UntilInsteadOfRangeTo (`style`), UnusedImports (`style`), UnusedPrivateMember (`style`).

## 3. Published rule sets measured

From Maven Central source jars. These are used up: whoever picks A4's second list should take others, and check
rule ids against the corpus, because three of Yandex's rules turned out to be in it.

| Artifact | Rules | Accepted | Run without stopping | Converted |
|---|---|---|---|---|
| `dev.androidbroadcast.rules.koin:detekt-koin4-rules:1.1.1` | 59 | 31 | 3 | 0 |
| `io.github.jasminguberinic:scanner-core:0.3.0` | 46 | 0 | 0 | 0 |
| `io.nlopez.compose.rules:detekt:0.7.0` (built in to greenlight) | 45 | 0 | 0 | 0 |
| `com.twitter.compose.rules:detekt:0.0.26` | 17 | 0 | 0 | 0 |
| `pl.setblack:kure-potlin:0.7.0` | 10 | 0 | 0 | 0 |
| `com.yandex.detekt:detekt-rules-ui-tests:0.1.1` | 6 | 2 | 1 | 2 |
| `com.javiersc.detekt-rules:banned-import:1.0.0-alpha.1` | 1 | 1 | 1 | 1 |
| 11 small sets: `io.github.mkohm:detekt-hint:0.1.5`, `dk.cachet.detekt.extensions:detekt-verify-implementation:1.2.8`, `io.github.kiolk:kiolk-detekt-rules:1.0.6`, `com.wolt.arrow.detekt:rules:0.5.0`, `com.eygraber.detekt.rules:style` and `:formatting:1.0.15`, `com.braisgabin.detekt:kotlin-compiler-wrapper:0.1.1`, `com.icapps.swaggervalidator:swaggervalidator-detekt:0.2.0`, `com.medly:detekt-extensions:0.0.2`, `com.pkware.detekt:import-extension:2.1.0`, drop-project's detekt extensions 0.1.3 | 15 | 0 | 0 | 0 |
| `dev.detekt:detekt-rules-*:2.0.0-alpha.7`, 10 modules | 194 | 21 | 20 | 15 |
| `io.gitlab.arturbosch.detekt:detekt-rules-*:1.23.8`, 10 modules | 209 | 12 | 10 | 10 |

## 4. The corpus

The 46 repositories of `tools/rulesrc/CORPUS-PARTITION.md`, each at its last commit before 2026-12-10 12:00 UTC, or
at the commit given where that was not available. `mozilla-firefox/firefox` was read at its head on 2026-12-22.

| Repository | Commit |
|---|---|
| AChep/keyguard-app | `95eb6a59600a7996292ac149501df1f5487d8756` |
| Certora/CertoraProver | `b65ac9c28aa22f5016bab6a586ae6625efa588ec` |
| DataDog/dd-sdk-android | `53734174d80386edc928028642f519a2d2bed480` |
| DavidVentura/offline-translator | `fe751ae426035629aab64de5f5065535b9357dd4` |
| Faire/faire-detekt-rules | `74522c463e9ffb5120b373a9f2c331d4ab5b4000` |
| Ivy-Apps/detekt-explicit | `11780838d0a333f4e671e24f8de8cb79b8e5b04e` |
| MartinStyk/apk-analyzer | `68f8480c2d207e5da097c854dda89036d62034b3` |
| MateriiApps/Gloom | `e77343b035bf606296bced7db7b6fc368cd0a5d0` |
| PrimalHQ/primal-android-app | `3d55fd8034b86179c3f8c2adfc48b226e41fe629` |
| ProtonMail/android-mail | `6694ad06b55ec4b823c0c2e89baa6b882701496f` |
| ProtonVPN/android-app | `5aaf31fb7589f45d70b729465cbd22883ebbb74f` |
| RBusarow/Dispatch | `4b231ef18802c064375eee7a58326f8283794dcd` |
| RevenueCat/purchases-android | `280f7424506bbc0a3cb45838c69bb73af9ffcdeb` |
| SkyHanniStudios/SkyHanni | `72aae0471c628d8588a526b1887f4f9fb7e42588` |
| UnitTestBot/usvm | `6450426fcf6d273dc3804fe6bbe949fde6db447f` |
| VKCOM/vkid-android-sdk | `7a18bdc301fb95b94d7968f49cdaf68d8b884414` |
| VKCOM/vkompose | `fee560b27096d6c98b4afbed4496c8a1df8bbff5` |
| airbnb/viaduct | `5c165f61888647717958a139d59949bc3f687995` |
| airwallex/airwallex-payment-android | `3f03783002d3a31f424aafac871c9541aa6d3082` |
| anthropics/anthropic-sdk-java | `887bf495570200916a44fa669b03739a577426b1` |
| appKODE/detekt-rules-compose | `578113d2d4a7879570e084ea4e4bfee64ec0ffa2` |
| aws/aws-toolkit-jetbrains | `e5ef22ea8740eaca1d80322729bda634ed5b43d3` |
| bitwarden/android | `b620cf47193a32ccf53cb1712bb8744e9a49850f` |
| cashapp/misk | `bbad13557efe43f1b95d801887e0b7fc736ab5ec` |
| corda/corda | `7b65b41399e5689b76d75bb9fb50371568a3919a` |
| detekt/detekt-custom-rule-template | `d2f693709f2d8d808c37576983f0b7760ccebebd` |
| divkit/divkit | `0080c2a64c85305669402628379b5f03d1ad663d` |
| element-hq/element-x-android | `470e728b9d740cdf6086d99c19efad10588576a1` |
| garfiec/Librechat-Mobile | `68df991572ceead7d961239b26be42629fbc05fa` |
| getknit/knit | `dcab11594edd78668f8a195df462fff266d4c7ba` |
| greenart7c3/Amber | `c2655ac578cc0fc51dfb656a52c0772cd6c58bee` |
| hbmartin/hbmartin-detekt-rules | `fc26cced352833f3984a07e67844e265777014f4` |
| inovait/kotlinova | `93178656dfb4d3b14734a6e2db309cecb78da3b5` |
| jonapoul/aktual | `66a9008f3319c01090f1ff779cd7c1b24eae9961` |
| kakao/prevue | `ee23e4b86050ae4f982a82db806f6237d8af818c` |
| livekit/client-sdk-android | `bee577403934effc30326bc25a16ba57b8774c1e` |
| mapbox/mapbox-search-android | `e95b2626f842dda2f1361e9a6bbee75c19403038` |
| oss-review-toolkit/ort | `5449a3a8f65b21ebb3ab4e9331c92bd9c6395b0b` |
| proto-at-block/bitkey | `b0e023281acca7e65b10e7c2a3c109b92c58f32e` |
| santimattius/structured-coroutines | `f3005374c957300080048056f63e52da05c5e640` |
| tangem/tangem-app-android | `2a729a864af679479e4c7e8ece1bf62cf5e26e32` |
| torlando-tech/columba | `843b63fd39ed85a8d6bfeb7d9a01b852a80c959f` |
| typesafegithub/github-workflows-kt | `e3056235acd5fc543c20da0022fa41af226522d2` |
| woocommerce/woocommerce-android | `a0a0dfa5a10317165253e62bbe72ca5a8a7700fe` |
| xebia-functional/xef | `727745d579fea55379b113b3bf774107d58b9ed4` |
