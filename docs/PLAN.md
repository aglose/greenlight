# Plan: full detekt, lint and ktlint coverage at today's speed

Covers issues #13 to #26 (tracked in #27), the checklists #41 to #50 that split #17 and #18 by
rule set, and the open parity bugs #33 and #35. Written 2026-12-04 against detekt 2.0.0-alpha.7,
lint 9.6 and ktlint 1.8.0 (the version both oracle projects use).

## Where we are

Measured on this branch, release build, 12 cores:

| Project | Files | Lines | Wall | CPU | Memory |
|---|---|---|---|---|---|
| HomeSafe | 1,273 Kotlin, 116 XML, 16 Gradle | 247k | 0.10 s | 0.63 s | 34 MB |
| Element X | 4,462 Kotlin, 2,538 XML, 281 Gradle | 501k | 0.38 to 0.51 s | 1.2 s | 262 MB |
| Large app (from #27) | about 12k Kotlin | | about 2 s | | |

What is missing (`greenlight rules --unported`, 30 entries after #80–#125, #64, #144, Batch 3,
`Deprecation` and the lint 9.6 batch below, all of them lint; it was 377 when this plan was written;
excluding 101 ktlint wrappers, the 1,071 implemented rules cover 637 lint, 280 detekt, 102 ktlint and 52 greenlight checks):

- **ktlint**: nothing in check mode (102 rules ported). In fix mode (#23), 82 of 101 standard
  rules have autofixers (`greenlight fix` CLI, 29 byte-exact fixtures across #68, #71, #75, #77,
  #117, and #134 which added `standard:indent` and `standard:wrapping`); all 19 remaining standard
  rules are report-only or no-ops in ktlint 1.8.0 itself. `greenlight fix --lint` applies lint's
  safe quick fixes as `lint --apply-suggestions` writes them (`src/lintfix.rs`, a port of
  `LintFixPerformer`): `DisableBaselineAlignment` so far, 10 byte-exact fixtures against lint 9.6
  (`tests/fixtures/lint-fix`); the other ~26 detectors with `autoFix()` fixes are to come. detekt
  2.0.0-alpha.7 has no auto-correct to port: no rule of its CLI implements `AutoCorrectable`.
- **detekt**: nothing unported. All 102 detekt type rules are ported (58 through #72, 42
  feasible `#41`–`#44` type rules across #121, #123, #124, #125, `UnsafeCast` in Batch 3, and
  `Deprecation` last, as the certain subset of the compiler's `DEPRECATION`: calls and type
  references of project declarations and Java libraries; what it leaves to detekt is in
  `docs/KNOWN-GAPS.md`).
- **lint**: 30 issues (down from 66 after #144 ported the 11 typed compose runtime checks,
  `WrongSdkInt`, `MissingExplicitUriGrant`, `ThreadConstraint`, `StaticInitializerThreadConstraint`
  and `CompileTimeConstant`, and #45 partially ported `Immutable`, against the lint 9.6 oracle,
  `MemberExtensionConflict` its certain subset after, and `CoreLibDesugaringV1`,
  `SimilarGradleDependency` and `UElementAsPsi` (#50) were ported; then the lint 9.6 batch: `GuardedBy`, `ReflectionAnnotation`, `MipmapIcons`,
  `BomWithoutPlatform`, `GradleDeprecatedConfiguration`, `InstantAppCall`, `CoilErrorFunction`, `ExpiredTargetSdkVersion`,
  `ExpiringTargetSdkVersion`, `FragmentGradleConfiguration`, `TestManifestGradleConfiguration`,
  `MissingKeepAnnotationPlugin`, `Aligned16KB`, `GlobalOptionInConsumerRules`, `LifecycleAnnotationProcessorWithJava8`,
  `MissingPurpose` and `InvalidPurposeString` from this list, and 25
  issues of library `lint.jar`s that were not on it; 637 ported). The 30 are triaged by blocker in
  `docs/CI-PARITY-PLAN.md` (B1.2): 12 need network or external data, 1 AGP build state,
  6 Java-only, 3 bytecode/library-only, 3 IDE-only, 3 Groovy-only, 2 other. All feasible lint-8.9-verifiable
  type checks from
  `CheckResult`, `UseCheckPermission`, `Range`, `WrongConstant`, `RestrictedApi`, `VisibleForTests`,
  `SetTextI18n`, `UnspecifiedRegisterReceiverFlag`, `UnusedAttribute`, `InlinedApi`, `NewApi`, `ResourceType`,
  `ResourceAsColor`, `WrongThread`, `OpenForTesting`, `ReturnThis`, `RequiresWindowSdk`,
  `SynchronizeOnValueBasedClass` (#78), the `#49` platform batch (#81),
  `AppCompatCustomView` + `Model::depends_on` (#82), `MissingPermission` (#84, Gradle manifest
  half via `.greenlight/model` library manifests in #86), `StaticFieldLeak` (#85),
  `AppBundleLocaleChanges` + `PictureInPictureIssue` + `AppCompatResource` + `CredentialDependency`
  (#86), `CustomSplashScreen` + `SetAndClearCommunicationDevice` + `QueryPermissionsNeeded` +
  `JavascriptInterface` + `ExportedPreferenceActivity` + `AddJavascriptInterface` (#87),
  `ScheduleExactAlarm` + `NotificationPermission` + `MissingOnPlayFromSearch` +
  `ClickableViewAccessibility` + `PublicKeyCredential` + `WatchFaceForAndroidX` (#88),
  `UnclosedTrace` + `MissingSuperCall` + `EmptySuperCall` + `WearableConfigurationAction` +
  `WearableActionDuplicate` (#90), `StateFlowValueCalledInComposition` +
  `FlowOperatorInvokedInComposition` (#91), `PrivateApi` + `DiscouragedPrivateApi` +
  `SoonBlockedPrivateApi` + `BlockedPrivateApi` on `PrivateApiDb` (#92), `DeprecatedSinceApi` +
  `DiscouragedApi` + `FileEndsWithExt` + `BrokenIterator` + `RequiresFeature` +
  `StringFormatTrivial` (#93), `IntentWithNullActionLaunch` + `UnsafeImplicitIntentLaunch` +
  `MutableImplicitPendingIntent` + `UnsanitizedFilenameFromContentProvider` +
  `LaunchActivityFromNotification` (#94), `DefaultEncoding` + `ImplicitSamInstance` + `NoOp` +
  `JobSchedulerService` + `ValidFragment` (#95), `GestureBackNavigation` + `SwitchIntDef` +
  `UnknownNullness` + `MutatingSharedPrefs` (#96), `WrongViewCast` + `Instantiatable` +
  `InnerclassSeparator` + `AnnotateVersionCheck` (#100), `AccessibilityScrollActions` +
  `AnimatorKeep` + `ObjectAnimatorBinding` + `SyntheticAccessor` + `UnsafeIntentLaunch` (#101),
  `Recycle` + `CommitTransaction` + `CommitPrefEdits` + `ApplySharedPref` + `Wakelock` +
  `WakelockTimeout` (#102), `Registered` + `Slices` + `ViewBindingType` +
  `WebViewApiAvailability` + `WrongThreadInterprocedural` (#103), `HalfFloat` +
  `AppCompatMethod` + `DiffUtilEquals` + `OnClick` (#104), `FragmentLiveDataObserve` +
  `FragmentBackPressedCallback` + `FragmentAddMenuProvider` + `UseRequireInsteadOfGet` +
  `DetachAndAttachSameFragment` + `InvalidFragmentVersionForActivityResult` (#106),
  `BadConfigurationProvider` + `IdleBatteryChargingConstraints` + `RemoveWorkManagerInitializer` +
  `SpecifyForegroundServiceType` + `SpecifyJobSchedulerIdRange` + `UseRxSetProgress2` +
  `EnqueueWork` + `PendingBindings` + `DontUseAccessibilityNodeInfoGetText` (#107),
  `UseSupportActionBar` + `UnsafeLifecycleWhenUsage` + `NullSafeMutableLiveData` +
  `UnsafeOptInUsageError` + `UnsafeOptInUsageWarning` + `WrongStartDestinationType` +
  `WrongNavigateRouteType` + `MissingSerializableAnnotation` + `MissingKeepAnnotation` (#108),
  Wave 4 (#110–#112, #116), and `GetLocales` + `VulnerableCordovaVersion` (#120)
  are now ported on `Typed`/`Model`, with `tests/lint_types.rs` (193 run, 1,716 decided) and
  `tests/model_lint.rs` (12 tests) running in GitHub Actions CI.
- **Java sources** are not parsed, and are out of scope for now (decided 2026-12-05): no rule of
  detekt, lint or ktlint reads a project's `.java` files. Java in libraries (class files) is read
  as before. The AGP project model is partial.

## Priorities

Set 2026-12-05, from a test of greenlight on a large Android project that is not one of the oracle
projects, with a lint baseline, more than one lint gate, and a lint jar of its own checks. The
counts are findings in that project's lint baseline. These come first, ahead of the rounds and
the order below.

1. **ConvertToWebp** (88 findings; an error in one of the project's gates). **Done in #79**:
   enabled in `ISSUES` and matches lint's exact `java.util.HashMap<File, Long>` tie-break
   (`UnixFileSystem.hashCode` + `HashMap.hash` + table capacity) for equal-sized largest images
   (24/24 exact against lint 9.6 on all icon fixtures, including all 12 tie cases).
2. **Ported checks that miss on that project:** IconMissingDensityFolder (132), VectorPath (42),
   TrustAllX509TrustManager (28), MissingTranslation (13). A baseline can hold stale entries, so
   start with one real lint run on the project to tell real misses from stale entries, then fix
   the misses. That run settles the open decision on a real lint report (under "Rounds"). **In-repo
   defensive audit done (#120):** verified all four detectors against lint 8.9.0 bytecode and
   adversarial fixtures (fixing `VectorPath` `XmlKind::Raw` / UTF-16 surrogate overflow,
   `TrustAllX509TrustManager` blank `;` / enum / `typealias` chains, and `MissingTranslation`
   3-letter language codes).
3. **Three checks shown as unported:** UnclosedTrace, PictureInPictureIssue and
   AppBundleLocaleChanges. **Done (#80, #86, #90).** `AppBundleLocaleChanges` and
   `PictureInPictureIssue` (including external AAR manifests via `.greenlight/model`) merged in
   #86; `UnclosedTrace` (intra-procedural CFG with depth-tracking DFS for suspend, early-return,
   and exception paths) merged in #90.
4. **Track M's merged manifest (#16) moves ahead of the remaining type rules**, for
   MissingPermission (38); then the transitive dependency graph, for AppCompatCustomView (13).
   **Done (#82, #84, #86):**
   - `AppCompatCustomView` and `Model::depends_on` transitive dependency-graph lookup **merged in #82**.
   - `MissingPermission` step 1 (calls of `@RequiresPermission` methods on `Typed`, `X::class`
     typing, and Java getters read as properties) **merged in #84**.
   - `.greenlight/model` library AAR manifests (`lib-manifest`, `manifest-set`, `kind`, `sdk`,
     `project-deps`) + `MissingPermission` manifest half in Gradle builds (with `tools:node="remove"`
     and silent fallback when manifests are absent) **merged in #86** alongside
     `AppBundleLocaleChanges`, `PictureInPictureIssue`, `AppCompatResource`, and
     `CredentialDependency`.
5. **StaticFieldLeak (#46), then DiscouragedPrivateApi (#45)**, once the decision on the data
   lint ships is made ("Still open" under track T). **Done (#85 and #92):** `StaticFieldLeak`
   merged in #85; `PrivateApi`, `DiscouragedPrivateApi`, `SoonBlockedPrivateApi`, and
   `BlockedPrivateApi` are now ported via lazy runtime loading of `private-apis.txt` from the
   installed SDK's `tools.lint-checks.jar` (`GREENLIGHT_LINT_CHECKS_JAR` / `ANDROID_HOME`).
6. **Custom lint jars.** Now: `[import]` of a real lint report, so the findings of the project's
   own checks are merged like those of other unported checks. This works today (`[import] lint`,
   documented in [CUSTOM-RULES.md](CUSTOM-RULES.md)); what is left is setting it up on the project.
   Later: rule packs, or a port with #26's API (merged in #113; worked examples in
   [CUSTOM-RULES.md](CUSTOM-RULES.md) §5, verified with `greenlight parity --custom`).
   **v0.2.4:** `greenlight model --lint-jars` reads the issue ids of each library `lint.jar` from its
   classes and says which greenlight ports, ports with types, or does not port; it lists the
   build's own `lintChecks` / `lintPublish` (ids from an external jar's classes or the lint
   project's sources), and `check` notes once that they do not run. The model records each
   module's `lint.jar`s, and a library check reports only where one of them has its issue
   (`NonObservableLocale` before Compose UI 1.11). `[[lint.modules]]` carries per-module minSdk and
   lint options without a model, and `init` writes it from the convention plugins.
7. **Parity on that project for the androidx and Compose checks ported natively** (#47, #48).
   22 of 24 in #48 (`#82`, `#86`, `#88`, `#90`, and Wave 3 `#106`–`#108` across Fragment, Work,
   Lifecycle, AppCompat, and Annotation Experimental) and 17 of 29 in #47 (`#91`, Navigation `#108`,
   and unclaimed Compose UI / Foundation / Activity / Material / Animation checks `#110`–`#111`) are
   now ported on `Typed`, `composable::in_composition`, and Compose/AndroidX CI AARs.
   **#47's remaining 11 Compose runtime type checks claimed (2026-12-06) by the session that ported
   MissingPermission, StaticFieldLeak and #91** remain untouched in `compose_runtime.rs`
   (`CoroutineCreationDuringComposition`, `UnrememberedState`, `MutableCollectionMutableState`,
   `AutoboxingStateValueProperty`, `RememberInComposition`, `FrequentlyChangingValue`,
   `OpaqueUnitKey`, `ProduceStateDoesNotAssignValue`, and the three `retain` checks); `ContextCastToActivity`
   was measured silent with `activity-compose 1.13.0`, and `[import]` covers anything unported.

8. **v0.2.4 batch 1, typed lint over-reports and lint baselines** (from an adopter's evaluation;
   reproduced with AGP 9.3.2 and the lint 9.4.0 command line). **Done:** `NewApi` / `InlinedApi` /
   `UnusedAttribute` judged per main project (`checkDependencies`), the model's `desugar` record,
   `ApiDetector`'s D8 backports, benign constants and version-check exits through `when` and an
   exiting `else`, `PrivateResource` over the dependency closure (its first real-oracle fixture),
   `UseKtx`'s `require-present`, `UnsafeOptInUsage*`'s `lint.xml` `opt-in` option, lint's
   `sameMessage` in both baseline matchers, `dependencies="true"` baselines matched against
   dependency modules, and an import report that gives a reason for each entry kept or unmatched.
   Measured: the scratch project `agp1` (two apps checking five modules) goes from 11 findings
   with 6 over-reports to the 8 the two real lint runs make, and the app's baseline holds all 7
   of its entries. HomeSafe's app baseline (170 entries, 162 of them naming dependency modules'
   files) holds 68 in the run, up from 8. The 102 left were not a model gap: 96 were
   `UnsafeOptInUsageError`, which annotation-experimental's `lint.jar` names only at run time
   (`"UnsafeOptInUsage" + level`), so the `lint-jar-set` gate turned it off everywhere; once on,
   a class declared in both `androidMain` and `iosMain` was left unresolved in either. Both fixed
   (the run-time ids are read from their stem, `classpath::RUNTIME_ISSUE_IDS`; a name declared in
   several source sets resolves to the one in the user's set), with lint's nearest-marker rule,
   Java synthetic accessors, static fields and assignment targets: 95 of the 96 now, the last
   one a finding lint gives no line (KNOWN-GAPS.md, "UnsafeOptInUsage"). See KNOWN-GAPS.md ("A
   module that other modules check as a dependency").

Everything else comes after: the rest of the port checklists (#41 to #50), layer 7, wave 2's
speed work and fix mode (#26 is done: #113).

**Custom detekt rules from source (`[detekt] rule-sources`).** v0.2.4 shipped the inventory:
`src/rulesrc/` reads a project's detekt rule modules (both API generations) from their Kotlin
source, works out each rule's status under the detekt configuration as detekt does for a plugin's
rule (measured by the probe rule sets in `tools/rulesrc/`), warns about every active rule, and
hands the rules that do not run to a detekt run (`rules --sources --not-running --format
detekt-yml`); `require-rule-sources`, `rule-sources-off` and `init`'s detection go with it. Over
the 46-repository corpus it finds every rule the providers register, with no id left unread (325;
`tools/rulesrc/CORPUS-INVENTORY.md`).

v0.3.0 runs them: the PSI view, loader, evaluator, stdlib and detekt shim (WP05-11, 13, 14,
`docs/RULESRC.md`) admit a rule whole when every row it reaches is proven, and run it in-process.
170 of the corpus's 325 rules are admitted (`tools/rulesrc/CORPUS-PARTITION.md`); every end-to-end
case (`tests/rulesrc.rs`: 2.x on alpha.5 and alpha.7, 1.x on 1.23.8, `.kts` scripts,
`[[detekt.sets]]`, suppression and configuration, the probe goldens) matches detekt's report and
baseline exactly; Element X's two rules run from `tests/detekt-rules`; the differential gate
(`tools/rulesrc/DIFFERENTIAL.md`, `DIFFERENTIAL-1X.md`) found 0 extra findings against real detekt.
Outcome and what is not done: `docs/V030-PLAN.md`.

**Two CI jobs, one baseline (after v0.3.0).** The baseline marks entries that came from a report and
holds them in runs without it; `check` and `baseline` take `--imported-only` and `--require-imports`;
the import flags take globs; `rules --lint-handoff` writes the Gradle lint skip list. Plan, measured
gaps and what stays open: `docs/TWO-TIER-CI-PLAN.md`; recipe: `docs/CUSTOM-RULES.md`, "Two jobs, one
baseline".

**Speed and memory (v0.3.0).** Hot-path fixes with unchanged findings, a tool's include/exclude
globs kept once per tool and indexed by directory, a per-file scope memo in the project checks, and
library and API caches keyed on version, commit, source hash and store format instead of the
executable's modification time. `check --stats` gains the setup breakdown, the conclusion, the
project checks and the 15 slowest rules. `greenlight model --only-stale` and `[model] stale`
(`hold`, `drop`, `fail`) belong to the same release. Numbers: `docs/V030-PLAN.md`.

## Rounds

Work goes in rounds of parallel agents, each on its own branch, each branch checked again against
the real tools before it is merged.

- **Round 1** (#32): nine detekt type rules, the project model, ktlint's first 48 rules, 20 lint
  checks.
- **Round 2** (#51): seven detekt type rules, a resolver that infers more, 31 ktlint rules, lint's
  Gradle options, baseline import.
- **Round 3** (#52 to #56): CI runs every test; ten detekt type rules; `[[detekt.sets]]` (#24); the
  second pass's overhead won back in part; lint checks on the resolver with library annotations and
  lint's API database (CheckResult, UseCheckPermission); ktlint `indent`, the wrapping rules and
  suppression. Flow typing (smart casts, `Nothing`, reachability) was started and is not merged.
- **Round 4, wave 1** (#58 to #62): 22 detekt type rules (below), with three small resolver changes;
  an image reader and nine of lint's icon issues; UnsafeNativeCodeLocation and PackagedPrivateKey
  from file headers; `<ignore regexp>` in `lint.xml`. NamedArguments and MissingUseCall became
  exact by staying silent where an argument's type is not certain.
  - detekt call idioms: UseRequire, UseRequireNotNull, UseCheckNotNull, UseAnyOrNoneInsteadOfFind,
    UnnecessaryApply, RedundantHigherOrderMapUsage, ExplicitCollectionElementAccessMethod,
    CharArrayToStringCall;
  - detekt declarations: AbstractClassCanBeInterface, MemberNameEqualsClassName, MissingSuperCall,
    ObjectLiteralToLambda, UnnecessaryBracesAroundTrailingLambda, SuspendFunWithFlowReturnType,
    SleepInsteadOfDelay, AvoidReferentialEquality, ReturnFromFinally;
  - the detekt rules with the most findings when turned on: UnnamedParameterUse, NamedArguments,
    MissingUseCall, MultilineLambdaItParameter, ImplicitUnitReturnType;
  - not merged: Java declarations for the resolver (track J step 1), parked when Java was put out
    of scope; flow typing (smart casts, `Nothing`, reachability, and four rules on it), held
    because a default run got 30 to 75% slower, mostly from UnreachableCode. The speed work
    since (bodies that cannot hold dead code are not walked, cheap not-null checks before the
    walk) brought it to about 5 to 10% on Element X without a classpath; it is on
    `claude/plan-round-4-5pmj4r`, still slower than it should be, and to be fixed later (see
    "Flow typing's cost" under track T).
- **Round 4, wave 2**:
  - merged:
    - flow typing + 10 detekt nullability/flow rules (#72);
    - resolver built-in arithmetic typing on numbers (#64);
    - lint on the bridge: Range, WrongConstant, RestrictedApi, VisibleForTests (#65); SetTextI18n
      and UnspecifiedRegisterReceiverFlag (#66); ResourceType and ResourceAsColor (#69);
      WrongThread (#70); OpenForTesting and ReturnThis (#73);
    - lint API levels on `ApiDb`: UnusedAttribute, InlinedApi and NewApi (#67; `WrongSdkInt`
      waits on API 36's `android.jar`);
    - ktlint fix mode, steps 1–4 (#68, #71, #75, #77, #23): `greenlight fix` CLI + 44 standard
      autofixers;
    - CI (#74): `tests/lint_types.rs` wired into GitHub Actions with cached SDK 35 + checksummed jars;
    - lint `RequiresWindowSdk` + `SynchronizeOnValueBasedClass` on the bridge (#78);
    - `ConvertToWebp` with Java's `HashMap<File, Long>` tie-break (#79, Priority 1);
    - plan count correction and Priority 3 triage (#80);
    - `#49` platform `Typed` batch: `GetContentDescriptionOverride`, `ShortAlarm`,
      `SetWorldReadable`, `SetWorldWritable` (#81);
    - `AppCompatCustomView` + `Model::depends_on` (#82, Priority 4);
    - `MissingPermission` on `Typed` (#84, Priority 4 step 1);
    - `StaticFieldLeak` on `Typed` (#85, Priority 5);
    - `.greenlight/model` library AAR manifests + `MissingPermission` Gradle manifest half +
      `AppBundleLocaleChanges`, `PictureInPictureIssue`, `AppCompatResource`,
      `CredentialDependency` (#86, Priority 3 & Priority 4 step 2);
    - `#49` & `#46` batch: `CustomSplashScreen`, `SetAndClearCommunicationDevice`,
      `QueryPermissionsNeeded`, `JavascriptInterface`, `ExportedPreferenceActivity`,
      `AddJavascriptInterface` (#87);
    - `#45`/`#46`/`#48`/`#49`/`#50` batch (#88): `ScheduleExactAlarm`, `NotificationPermission`,
      `MissingOnPlayFromSearch`, `ClickableViewAccessibility`, `PublicKeyCredential`,
      `WatchFaceForAndroidX`;
    - Priority 3 completion + `#45`/`#48`/`#50` batch (#90): `UnclosedTrace`,
      `MissingSuperCall`, `EmptySuperCall`, `WearableConfigurationAction`,
      `WearableActionDuplicate`;
    - `#47` Compose runtime, first two (#91): `StateFlowValueCalledInComposition`,
      `FlowOperatorInvokedInComposition`, on a shared `isInvokedWithinComposable` port, parameter
      `@Composable`/`noinline`/`crossinline` flags (library store format 4), and the Compose
      runtime AARs on CI's lint classpath;
    - Parity & Priority 5 completion (`#33`, `#35`, `#45`, #92): `.java` fact discovery
      independent of `include` (`#35`), `[detekt] config-version = "2.0.0-alpha.5"` in
      `UnusedPrivateProperty` and `UnusedParameter` (`#33`), `inventory::NOT_PORTED` duplicate /
      already-ported cleanup + guard test, and `PrivateApiDetector` (`PrivateApi`,
      `DiscouragedPrivateApi`, `SoonBlockedPrivateApi`, `BlockedPrivateApi`) on `PrivateApiDb`;
    - `#45`/`#49` correctness & string format batch (#93): `DeprecatedSinceApi`,
      `DiscouragedApi`, `FileEndsWithExt`, `BrokenIterator`, `RequiresFeature`, and
      `StringFormatTrivial` on `Typed`;
    - `#46` security & notification batch (#94): `IntentWithNullActionLaunch`,
      `UnsafeImplicitIntentLaunch`, `MutableImplicitPendingIntent`,
      `UnsanitizedFilenameFromContentProvider`, and `LaunchActivityFromNotification` on `Typed`;
    - `#45` correctness batch (#95): `DefaultEncoding`, `ImplicitSamInstance`, `NoOp`,
      `JobSchedulerService`, and `ValidFragment` on `Typed`;
    - `#49` platform APIs batch (#96): `GestureBackNavigation`, `SwitchIntDef`,
      `UnknownNullness`, and `MutatingSharedPrefs` upgraded on `Typed`;
    - Wave 0–2 swarm completion (#99–#104): shared intra-procedural `DataFlowAnalyzer` +
      checksummed AndroidX/Compose AAR lint classpath (`#99`); `WrongViewCast`, `Instantiatable`,
      `InnerclassSeparator`, `AnnotateVersionCheck` (`#100`); `AccessibilityScrollActions`,
      `AnimatorKeep`, `ObjectAnimatorBinding`, `SyntheticAccessor`, `UnsafeIntentLaunch` (`#101`);
      `Recycle`, `CommitTransaction`, `CommitPrefEdits`, `ApplySharedPref`, `Wakelock`,
      `WakelockTimeout` (`#102`); `Registered`, `Slices`, `ViewBindingType`,
      `WebViewApiAvailability`, `WrongThreadInterprocedural` (`#103`); `HalfFloat`,
      `AppCompatMethod`, `DiffUtilEquals`, `OnClick` (`#104`);
    - Wave 3 swarm completion (#106–#108, 24 `#47`/`#48`/`#49` AndroidX & UIAutomator checks):
      `FragmentLiveDataObserve`, `FragmentBackPressedCallback`, `FragmentAddMenuProvider`,
      `UseRequireInsteadOfGet`, `DetachAndAttachSameFragment`,
      `InvalidFragmentVersionForActivityResult` (`#106`); `BadConfigurationProvider`,
      `IdleBatteryChargingConstraints`, `RemoveWorkManagerInitializer`,
      `SpecifyForegroundServiceType`, `SpecifyJobSchedulerIdRange`, `UseRxSetProgress2`,
      `EnqueueWork`, `PendingBindings`, `DontUseAccessibilityNodeInfoGetText` (`#107`);
      `UseSupportActionBar`, `UnsafeLifecycleWhenUsage`, `NullSafeMutableLiveData`,
      `UnsafeOptInUsageError`, `UnsafeOptInUsageWarning`, `WrongStartDestinationType`,
      `WrongNavigateRouteType`, `MissingSerializableAnnotation`, `MissingKeepAnnotation` (`#108`);
    - Wave 4 swarm completion (#110–#112, #116, 31 checks): 5 Compose activity/lifecycle/
      material/animation checks (`#110`); 8 unclaimed Compose UI and Foundation checks (`#111`);
      `WearRecents`, `ActivityIconColor`, `KotlincFE10`, `UastImplementation`,
      `LintImplDollarEscapes`, `LintImplUseUast`, `LintImplPsiEquals`, `LintDocExample`,
      `NioDesugaring` (`#112`); `KaptUsageInsteadOfKsp`, `DuplicatePlatformClasses`,
      `GradleCompatible`, `AppIndexingService`, `GradleOverrides`, `WearableBindListener`,
      `MockLocation`, `PrivateResource`, `IncompatibleMediaBrowserServiceCompatVersion` (`#116`);
    - Wave 7 worker items, merged ahead of Waves 5–6: `#26` `Detector`/`Rule`-shaped API,
      `greenlight parity --custom` and 3 worked examples (`#113`); adversarial audit of the
      Wave 1–4 checks against lint 9.6 (`#114`). The audit found that Waves 1–4 used lint 8.9 as
      oracle: it fixed over-reports in `dataflow.rs` (expression bodies), Wakelock, DiffUtilEquals,
      and `sem/flow.rs` (NullSafeMutableLiveData), re-recorded 9 fixtures with lint 9.6, and made
      `tools/lint/oracle.sh` AAR-aware. **New lint fixtures must use lint 9.6.**
    - Wave 5 swarm completion (`#117`, `#119`, `#120`): ktlint 1.8.0 autofixers expanded from
      44 to 80/101 standard rules across 6 new modules with 25 byte-exact fixtures (`#117`, `#23`);
      `#40` engine pass-2 & semantic memoization speedup (`#119`, reducing 5,017-file pass-2
      wall time `57.1s -> 40.6s` `-29%` and type-pass parsing `168.2ms -> 0.0ms` with
      byte-identical 825-rule findings); Priority 2 `javap` + `lint 8.9.0` defensive audit
      (`IconMissingDensityFolder`, `VectorPath`, `TrustAllX509TrustManager`, `MissingTranslation`),
      `#21` `lint.xml` `<option name="..." value="..."/>` parsing & inheritance resolution,
      `#16` `.greenlight/model` `placeholder`/`res-value`/`build-config-field` records, and
      `GetLocales` + `VulnerableCordovaVersion` (`#120`, `#19`).
    - Stability & Wave 6 swarm completion (`#122`, `#121`, `#123`–`#125`): `Exported` `OnceLock` ->
      `RwLock<Registry>` plugin race fix + `tests/plugin.rs` serialization (`#122`); all 42
      feasible detekt type rules across `#41` potential-bugs (`9`, `#121`), `#42` standard-library
      (`9`, `#123`), `#44` coroutines & performance (`6`, `#123`), and `#43` style (`18`: `#124` +
      `#125`) — bringing detekt type coverage to `100/102` (`0` extra / `0` missed across all 42
      new `detekt 2.0.0-alpha.7` oracle fixtures) and total unported rules down to `77` (`953` ported).
  - **Done for in-repo waves (see `docs/SWARM-PLAN.md`, `### Wave 7 — coordinator sign-off`):**
    CI run `47755769636` (`tools/ci/test.sh` on `25361694`, `RUSTFLAGS="-D warnings"`,
    `GREENLIGHT_REQUIRE_CLASSPATH=1`) passed every test binary with zero warnings and zero
    over-reports. Only the external-project Priority 2 (`./gradlew lint` triage) & Priority 6
    (`[import] lint` setup) runs, the 11 claimed `compose_runtime.rs` checks, and the hard-blocked
    checks remain outside this repo.
- **Later:** the merged manifest and variants (#16), the rest of the lint type checks, fix mode
  for detekt and lint. Not planned: Java sources (#15).

Open decisions: a per-file result cache (speed rule 4 says caches hold only immutable inputs;
decide after the shared-resolution work shows what is still needed). A real lint report with
types on (a Gradle run that may download dependencies) is settled by priority 2, which makes one.

What the 102 detekt rules ask of the compiler, from a grep of detekt's sources (approximate; the
first task of track T confirms it rule by rule):

| Needs | Rules | Examples |
|---|---|---|
| References to declarations only | about 20 | UnusedImport, UnusedParameter, UnusedVariable, NoNameShadowing, AbstractClassCanBeInterface |
| Resolved calls | about 40 | ImplicitDefaultLocale, UnnecessaryApply, SpreadOperator, VarCouldBeVal, ForbiddenMethodCall |
| Expression types and nullability | about 35 | UnsafeCallOnNullableType, HasPlatformType, DoubleMutabilityForCollection, InjectDispatcher |
| "Is this expression's value used" | 4 | IgnoredReturnValue, OptionalUnit, UnusedUnaryOperator, ReturnFromFinally |
| The compiler's own diagnostics | 5 | UnnecessarySafeCall, UnnecessaryNotNullOperator, UnreachableCode, UnsafeCast, Deprecation |

## Speed rules

These are the constraints every track below is held to.

1. **The syntactic path does not get slower.** A run with no semantic rule on does no semantic
   work. CI runs the three benchmarks above and fails on a regression of more than 5%.
   The synthetic-monorepo benchmark (`bench/synth/`, README there) is that gate: a generated
   400-module Hilt/KSP/Compose app (~11k main Kotlin files, ~25k generated files under `build/`),
   BASE and HEAD in interleaved rounds over the full, `--no-types`, `--ktlint`, cold-cache, narrow,
   `--changed-since`, baseline and `fix --dry-run` runs, failing when a scenario's median
   same-round wall ratio passes 1.05 (and its p25 1.025). `.github/workflows/perf.yml` runs it
   nightly (main against the latest release) and on pull requests labelled `perf`.
2. **Budget with semantic rules on, library index warm: at most twice today's wall time** on each
   benchmark (0.2 s, 1 s, 4 s). This is a target, not a measurement: the spike in track T
   measures it before anything else is built on it.
3. **No Gradle, compiler or JVM on the pull request path.** The classpath and the AGP model come
   from a file (track M).
4. **Caches hold only immutable inputs:** one index per library artifact, keyed by its content
   hash, and the Gradle model, keyed by the hash of the build scripts. Project sources are still
   read cold every run. #13 suggests caching the index per source file; this plan leaves that out
   until a measurement asks for it, because indexing falls out of the parse we already do and a
   source cache adds invalidation risk.
5. **Lazy and memoised.** Resolve only what an active rule asks about; infer a declaration's type
   once.
6. **Unknown is an answer.** Every semantic query returns a value or `Unknown(reason)`. A rule
   that gets `Unknown` reports nothing, and the imported report of the real tool fills it in
   (`import.rs` already merges this way). Missing inputs lower recall, never precision.

## Tracks

Five tracks, in separate parts of the tree, so they can run in parallel.

### Track W: no new engine work (start now)

Each closes an issue on its own.

- **#20** the source-decidable lint checks still unported (Gradle script checks, LintImpl*, and
  the others it lists). Several wait on the version catalog reader from track M.
- **#24** per-file-set detekt configs (`[[detekt.sets]]`): done in round 3. Each set is a detekt
  run of its own (an `Engine` over its files), merged into the main run; fixtures in
  `tests/fixtures/detekt-sets/` were made with the real detekt, one run per set.
- **#21** `[lint]` keys for the Gradle DSL options, a severity-aware gate (informational never
  fails, `warnings-as-errors`), `lint.xml` `<option>`s (`#120`), and per-module `lint.xml` are done;
  convention-plugin options via the Gradle model dump remain.
- **#25** `greenlight baseline --import`: detekt, lint and ktlint baselines, each matched with its
  tool's own semantics; unmatched entries of unported rules kept in a pending section.
- **#19, first half** file sizes and header bytes (image dimensions and format, ELF magic, key
  markers), read lazily in `finish`. Images: done in round 4 (`ConvertToWebp` in `#79`,
  `ActivityIconColor` in `#112`, `VulnerableCordovaVersion` in `#120`; `InvalidPackage` `.jar`-only
  and `TrulyRandom` `.class`-only kept in `NOT_PORTED`). `src/image/` answers as `ImageIO`
  does (format by content, the size a reader states, `getRGB` pixels of PNG and GIF, JPEG as
  opaque, lint's WebP header) or says unknown; checked pixel for pixel against JDK 21 on 847
  files. `Project::read_files` reads each file once, on every core. Ported: IconExtension,
  IconDipSize, IconDuplicates, IconDuplicatesConfig, IconColors, IconLauncherShape,
  IconExpectedSize, WebpUnsupported, TilePreviewImageFormat, ConvertToWebp, ActivityIconColor,
  and VulnerableCordovaVersion.
- The 9 compose-rules placeholders.
- **#35 — Done (#92):** MissingClass, and the other checks that ask whether a Java file may
  declare a class (`Project::java_may_declare`), depended on `include`: `Engine` sent `.java`
  files through `wanted()`, so a Kotlin-only `include` (the README's own example) recorded no
  Java facts and MissingClass over-reported (37 findings on one project, 0 with the `.java` files
  included). Fixed in `Engine` (`walk` and `list`) so `FileKind::Java` honours `exclude` (such as
  `**/build/**`) regardless of `include`, keeping Java out of scope as a language (track J).
- **#33 — Done (#92):** `[detekt] config-version = "2.0.0-alpha.5"` now passes
  `RuleConfig::detekt_version` to rules and switches `UnusedPrivateProperty` (suppresses `"only
  used as constructor parameter"` and checks unused non-`val`/`var` primary and secondary
  constructor parameters as `"Constructor parameter ... is unused."`) and `UnusedParameter` (skips
  constructor parameters and matches syntactic references in enclosing functions) to match alpha.5;
  any other per-rule differences are listed in `docs/KNOWN-GAPS.md`.
- **detekt baseline matching (v0.2.4, plan 1.3) — Done:** ktlint wrapper findings carry the
  node detekt 2.0.0-alpha.5 names them by (the node the ktlint rule was visiting), tried as a
  second signature by `baseline --import` (Element X's alpha.5 baseline with the wrapper: 36,395
  unmatched to 0); alpha.5 behaviour for `CognitiveComplexMethod`, `OutdatedDocumentation`,
  `RedundantVisibilityModifier`, `TrimMultilineRawString` and `MultilineRawStringIndentation`;
  an empty error element binds left (the `EndOfSentenceFormat` / `UndocumentedPublicProperty`
  misses on shared lines); a set over `*.gradle.kts` leaves scripts no set took out of the main
  run; a brace-less `if`'s signature drops its trailing comment; `ImplicitUnitReturnType`
  defaults `ignoreAnnotated` to `['Test']`. The fixture baselines under real alpha.5 went from 140
  unmatched of 77,459 to 51, none from these rules.

### Track K: ktlint (#22, then #23)

ktlint works on the syntax tree with white space and comments as leaves. greenlight's tree leaves
them out but the lexer keeps every token's offsets, so the white space is the gaps.

1. **Tree view.** Print ktlint's full AST (done with `tools/ktlint/run.sh ast` and `leaves`, not `tools/psidump`) (white space, comments,
   KDoc). Add a view over the existing tokens and tree that yields the same leaves. No parser
   change is expected; the comment binders in `psi.rs` already place comments as PSI does.
2. **`.editorconfig` reader:** sections and globs, walk up to `root = true`, the properties
   ktlint reads (`ktlint_code_style`, `ktlint_standard_<rule>`, `max_line_length`, `indent_size`,
   `ij_kotlin_*`, the per-rule options), and the default table for each code style.
3. **Inventory** generated from ktlint 1.8.0's own rule providers, as detekt's was: `standard`
   and the experimental rules, a new `Origin::Ktlint`.
4. **Rules, check only, in three groups:** token-local rules first (spacing, `no-*`,
   modifier order, import ordering, final newline, max line length, naming, filename); then
   trailing commas, annotations, comments and blank lines; then the wrapping, indentation and
   signature family, which is most of the difficulty. Before the third group, confirm from
   ktlint's engine that lint mode reports against the unmodified file; if a rule's report depends
   on an earlier rule's fix, check mode needs the edits from step 6.
5. **Suppression and reports:** `@Suppress("ktlint:standard:<rule>")`, what 1.8.0 does with
   `ktlint-disable` comments, ktlint's baseline (through #25). detekt's `ktlint` wrapper rule set
   maps onto the same rules under detekt ids and config keys; the wrapper embeds its own ktlint
   version, so differences are version-gated the way #1 and #2 need anyway.
6. **Fix mode (#23).** Rules emit edits as text ranges; `greenlight fix` applies them, reparses
   and reruns until stable, at most three times as ktlint does. Fixtures are ktlint's own
   before/after tests, byte for byte. detekt's auto-correct and lint's safe quick fixes reuse the
   same edit machinery afterwards.

Speed: these rules are local to a token or a node and join the one walk. 447 rules cost 100 ms
on HomeSafe today, so about a hundred more of the same shape should cost in proportion. The
indentation rule is one linear pass per file.

**Status (steps 1 to 5, first group of step 4).** The oracle is ktlint 1.8.0 run from the Gradle
cache by `tools/ktlint/run.sh` (its CLI's dependencies are not on disk, so a small driver calls the
engine and its checkstyle reporter); `tools/ktlint/fixture.sh` makes a fixture's `expected.xml`.
There is no sources jar, so the rules were ported from decompiled bytecode and the fixtures are
greenlight's own cases, not ktlint's tests. The leaves (`src/kotlin/leaves.rs`, `dump --leaves`) are
identical to ktlint's on every file of HomeSafe and Element X but for `$$"`, which the compiler
lexes as two tokens. Lint mode does report against the unmodified file (one pass,
`NoneAutocorrectHandler`), and identical findings are reported once. ktlint reports nothing but a
parse error for a file the compiler rejects, so no ktlint rule runs on a file with a syntax error
or one of the newer constructs greenlight accepts (`ktlint::compiler_rejects`). Not done then:
`ktlint-disable` comments, formatter tags, `no-unused-imports`, and the other groups (all done
since, `indent` aside: see the third group below). Cost of the
48 rules on all cores: HomeSafe 121 to 142 ms, Element X 386 to 421 ms. The comment and spacing
group (comment-spacing, no-consecutive-comments, no-single-line-block-comment,
block-comment-initial-star-alignment, comment-wrapping, discouraged-comment-location (a no-op in
1.8.0), the four `*-comment` rules, kdoc, kdoc-wrapping, then-spacing, try-catch-finally-spacing,
string-template, unnecessary-parentheses-before-trailing-lambda, mixed-condition-operators) adds no
measurable cost; a comment's parent node is `ktlint/comment_util.rs`.

**Status (second group: trailing commas, annotations, blank lines, bracing).** Ported, check
only: `trailing-comma-on-call-site`, `trailing-comma-on-declaration-site`, `annotation`,
`annotation-spacing`, `blank-line-before-declaration`, `blank-line-between-when-conditions`,
`no-blank-line-in-list`, `spacing-between-declarations-with-annotations`,
`spacing-between-declarations-with-comments`, `if-else-bracing`, `when-entry-bracing`,
`multiline-if-else`, `multiline-loop`. None needs the wrapping or indentation machinery: their
multiline tests read the unmodified file, and the indent ktlint computes is used only when
autocorrecting. A node's siblings in the compiler's tree (its own tokens, the white space and
comments between its elements, the code sibling before it) come from `ktlint/tree_util.rs`. With
`standard:wrapping` disabled and a trailing-comma rule enabled ktlint refuses to run at all, so
there is nothing to match there; greenlight skips the trailing-comma rules. Exact (no miss, no
extra) on every fixture and on both real projects, also on copies of them with the code style
set to `ktlint_official` (and one to `android_studio`) and on one's generated sources.

**Status (third group: wrapping and signatures; suppression).** Ported, check only, every
standard rule of 1.8.0 but `indent`: `function-expression-body`, `function-literal`,
`multiline-expression-wrapping`, `chain-method-continuation`, `class-signature`,
`argument-list-wrapping`, `wrapping`, `statement-wrapping`, `parameter-list-wrapping`,
`string-template-indent`, `if-else-wrapping`, `chain-wrapping`, `binary-expression-wrapping`,
`condition-wrapping` (a no-op in 1.8.0), `enum-wrapping`, `context-receiver-wrapping`,
`context-receiver-list-wrapping`, `parameter-wrapping`, `property-wrapping`,
`expression-operand-wrapping` (experimental) and `function-signature`. Lint mode reports against
the unmodified file for all of them: a rule's dry runs (`class-signature`, `function-signature`)
compute lengths as if fixed but change nothing, and no finding depends on another rule's fix. Their
line measures are ktlint's own (`ktlint/line_util.rs`: `leavesOnLine20`, `dropTrailingEolComment`,
`lineLength`, quirks included), and the indents some compare against are ktlint's `indent20`.
Suppression as 1.8.0 does it: `@Suppress`/`@SuppressWarnings` as before, and, with
`ij_formatter_tags_enabled`, the ranges between formatter tag comments; `ktlint-disable` comments
suppress nothing any more. The engine's own rule `internal:ktlint-suppression` reports
`ktlint-disable`/`ktlint-enable` directives and `ktlint:` ids in annotations that name no rule or
lack the rule set; ids of other rule sets (`ktlint:compose:…`) are taken as loaded, since ktlint's
answer depends on which rule sets the run loads. Not matched: with `indent_size = unset`,
`string-template-indent` crashes ktlint on a raw string with `.trimIndent()` and ktlint then
reports only that error for the file.

### Track M: the project model (#14 classpath, #16, parts of #21)

One mechanism for everything Gradle knows that the sources don't say.

- **`greenlight model`**: a Gradle init script that writes one file per build: for each module
  and variant, the resolved compile classpath (coordinates and paths), source sets, module
  dependencies, manifest placeholders, `resValue` and `buildConfigField`, the `lint { }` options,
  Kotlin compiler options and the compiler plugins applied (Compose, serialization, Parcelize,
  all-open).
- **Keyed by a hash** of what the build scripts, version catalogs, `gradle.properties` (less the
  daemon's tuning) and lockfiles say, with each file's hash kept in the model (v0.2.4). CI
  regenerates it only when that hash changes (pull requests that touch the build) and caches it
  otherwise. When the model is out of date for some modules only, `check` keeps it and withholds
  the rules that need it there; when it is out of date as a whole, `check` fails (exit 2) unless
  `stale-model = "ignore"` (the old warn-and-drop). When absent, greenlight says so and treats
  library types as unknown.
- **Version catalog reader** (`gradle/*.versions.toml`).
- **Merged manifest** per variant (library AAR manifests, `kind`/`sdk`/`project-deps`, and
  `tools:node="remove"`/`removeAll` merged in #86; placeholders remain) and **cross-module
  resources** for `checkDependencies`. Cross-module `@dimen` lookup for SpUsage and
  NegativeMargin, and App Links' `@string` lookup limited to the compile classpath's modules as
  lint's resource repository holds them (`resource_scope.rs`, measured against `:app:lint`). Not
  planned: a port of AGP's manifest merger (`tools:node`/`replace`/`strict`, element keys, merge
  errors), which each manifest check models only where the merge cannot differ from the union.
  Next: the effective per-variant `manifestPlaceholders` (variant API overrides included) in the
  model, for AppLinksValid.
- Where a build script is declarative enough greenlight keeps reading it directly, as today; the
  model overrides.

### Track T: types (#13, #14, #17, #18, #19 second half, #26)

**T0, the spike. Go or no-go for the rest of the track.** The thinnest slice through every
layer, enough to port three rules of different shapes: NoNameShadowing (scopes only),
UnusedPrivateProperty (references in a file) and ImplicitDefaultLocale (a call resolved to a
library member; 121 baseline entries in #17). It answers three questions with numbers: does the
run stay inside the budget, what share of the real detekt's findings is decided natively, and
are there zero over-reports. If the budget fails, the fallbacks are, in order: narrower lazy
evaluation, then semantic rules on changed files only for pull requests (index everything,
resolve bodies only where the diff is).

**T0 result (2026-12-04): go, with two conditions.** Built: declaration stubs and a symbol
table (`src/sem/stub.rs`), a library reader for jars, aars, jmods, class files and Kotlin
metadata (`src/classpath/`), name, call and lambda resolution with three-valued answers
(`src/sem/`), a second pass in the engine, `--classpath FILE`, and the three rules. Oracle: detekt
2.0.0-alpha.7 with `--analysis-mode full`, on its own test cases and on two projects.

| | detekt's findings | matched | undecided | over-reports |
|---|---|---|---|---|
| detekt's test cases (117 files) | 53 | 53 | 0 | 0 |
| HomeSafe (1,273 files) | 46 that hold up, of 78 | 39 | 7 | 0 |
| Element X (4,462 files) | 9 that hold up, of 10 | 9 | 0 | 0 |

The findings that do not hold up come from how the oracle was run, not from detekt's rules: 32
are properties of classes declared once per Kotlin Multiplatform target, which one flat detekt
run reads as redeclared and then calls unused; one is under `@Suppress("unused")`, an alias the
oracle's configuration left out. The 7 undecided are nested lambdas whose `it` hangs on a type
that needs inference from arguments or from a lambda's result. ImplicitDefaultLocale has no
finding in either project: only the test cases exercise it.

| all 451 rules on, 12 cores | main | with the three rules and libraries | real detekt, three rules |
|---|---|---|---|
| HomeSafe | 80 ms, 39 MB | 130 to 150 ms, 109 MB (1.6x to 1.9x) | 43 s, 3.3 GB |
| Element X | 360 ms, 244 MB | 460 ms, 294 MB (1.3x) | 49 s, 4.2 GB |

Inside the budget for three rules. The worst case was not, at the spike (see the first
condition below for where it stands now): resolving every call, qualified
expression and lambda (`GREENLIGHT_SEM_STRESS=1`; about 200,000 calls and 300,000 expressions
per project) takes 350 to 400 ms on HomeSafe (4.4x to 5x) and about 850 ms on Element X (2.4x).
In that run 82% and 77% of calls, 72% and 68% of expression types and 83% and 89% of lambdas
are known. The unknown answers are mostly a receiver whose type is not known, then an import
that names nothing in the sources or libraries (generated code, mostly), then a lambda whose
expected type is not known.

Conditions for the rest of the track:

1. **The resolver gets cheaper before many rules lean on it.** First round done (same day):

   | 12 cores, all rules on | main | three type rules | every call and lambda resolved |
   |---|---|---|---|
   | HomeSafe | 80 ms, 39 MB | 120 ms (was 130 to 150), 115 MB | 180 ms (was 350 to 400), 189 MB |
   | Element X | 370 ms, 244 MB | 400 to 410 ms (was 460), 313 MB | 510 ms (was 850), 417 MB |

   The second pass alone went from 250 to 85 ms on HomeSafe and from 315 to 113 ms on Element X
   in the worst case, with the same findings and the same counts of known and unknown answers,
   run after run. What did it, by profile: the first pass keeps each Kotlin file's text
   (reading a file again cost several times what parsing it does); names the default imports
   cannot have are dropped by one lookup in a table built once, and a package only the project
   declares asks the libraries nothing; a declaration's signature is resolved once for all
   workers; member lists and scopes are kept per worker without a string built per lookup;
   type names are shared, not copied; a faster hash. Still to do, in order of what the profile
   shows: the library index on disk (layer 2; a tenth to a quarter of the worst case is
   inflating and decoding the same class files every run, and 9 to 14 ms goes to reading the
   archives' directories), then the remaining allocation in call resolution. Memory roughly
   triples on HomeSafe: the kept sources are a tenth of that, the workers' tables and the
   decoded libraries the rest.

   Second round, the libraries kept between runs (2026-12-04). What a run asks of the
   libraries is kept in one file per classpath in the user's cache directory, and the next
   run opens no archive at all:

   | 12 cores, all rules on, other builds running | main | three type rules: reading the libraries, from the kept file | every call and lambda: reading, from the kept file |
   |---|---|---|---|
   | HomeSafe | 100 ms, 41 MB | 140 ms, 115 MB; 110 ms, 89 MB (1.1x) | 200 ms, 192 MB; 180 ms, 154 MB (1.8x) |
   | Element X | 370 ms, 244 MB | 430 ms, 343 MB; 390 ms, 314 MB (1.05x) | 510 ms, 443 MB; 470 ms, 390 MB (1.3x) |

   The type rules' own share (symbol table, libraries and second pass, best of five): 34 to
   20 ms on HomeSafe and 46 to 25 ms on Element X for the three rules, 127 to 92 ms and 199
   to 102 ms in the worst case. Of that, opening the classpath and building the symbol table
   went from 10 to 2.5 ms and from 16 to 31 ms down to 5 ms. The run that writes the file
   pays 2 to 5 ms for it. The findings are byte for byte the same reading the libraries,
   writing the file, reading from it, and reading from a file another kind of run filled in
   part; the machine was busy during these measurements, so the ratios are against main in
   the same batch.

   The file is not the per-artifact, memory-mapped index layer 2 describes below. It holds
   the hash of every package and class name of the classpath (so "no such class" needs no
   archive) and the answers that were asked for (a class, a package's top-level names, the
   functions of one name), each under its question. Why: the standard library has no memory
   mapping, and a file of answers lets a warm run skip the archives' directories as well,
   which on Element X's 720 archives was the largest fixed cost. It belongs to one list of
   archives with their sizes and times and to one build of greenlight; anything else, or a
   damaged file, and the archives are read again. A question no earlier run asked opens the
   archives and its answer is added. `--no-cache`, `GREENLIGHT_CACHE_DIR` and `[types] cache`
   say where, or that nothing is kept. Still to do here: the remaining allocation in call
   resolution; what the second pass costs now is parsing each file again and the resolver
   itself.
2. **Every type rule ships with a report from the real detekt on real projects, not only its
   test cases.** Two wrong readings of mine passed all of detekt's cases and were caught by the
   projects and by a probe: a companion object's private property is visible in its class (98
   over-reports for a few minutes), and a constructor's argument name (`Foo(size = 3)`) is not
   a use of the property. Both are fixture cases now. `sem-parity` is a gate, not a report.

Learned on the way, now in the code: local declarations win over members even of a class
declared inside their function (the compiler looks through every local scope first);
multiplatform sources need the symbol table per target (today a class declared twice is
unknown, which is safe and loses recall); an oracle for a multiplatform project has to be run
per target. Not built yet from the T0 scope: the model command (the classpath came from a
Gradle init script kept outside the repository) and module visibility in the symbol table.

**Ports so far (2026-12-04): sixteen of the 102.** NoNameShadowing, UnusedPrivateProperty,
ImplicitDefaultLocale, UnusedParameter, VarCouldBeVal, DoubleMutabilityForCollection,
InjectDispatcher, ArrayPrimitive, ForbiddenVoid; then UnusedPrivateFunction, UnusedVariable,
UnusedImport, LongParameterList, UseOrEmpty, BooleanPropertyNaming and
NonBooleanPropertyPrefixedWithIs; in round 3 UseEmptyCounterpart, UseIsNullOrEmpty, UnnecessaryFilter, AbstractClassCanBeConcreteClass and RedundantSuspendModifier. Round 4, call idioms: UseRequire, UseRequireNotNull, UseCheckNotNull, UseAnyOrNoneInsteadOfFind, CharArrayToStringCall, RedundantHigherOrderMapUsage, ExplicitCollectionElementAccessMethod and UnnecessaryApply. In round 4, of the rules that report the most: MultilineLambdaItParameter, ImplicitUnitReturnType, UnnamedParameterUse, NamedArguments and MissingUseCall. How a port is done, and what the oracle gets wrong, is in
`docs/PORTING-TYPES.md`; the scripts are in `tools/types/`.

Round 4, declarations: AvoidReferentialEquality, SuspendFunWithFlowReturnType, ReturnFromFinally, MemberNameEqualsClassName, UnnecessaryBracesAroundTrailingLambda, SleepInsteadOfDelay, ObjectLiteralToLambda, MissingSuperCall, AbstractClassCanBeInterface.

Round 3, throwables and spreads: ObjectExtendsThrowable, SpreadOperator,
InstanceOfCheckForException, ErrorUsageWithThrowable and UseCheckOrError. Against the real
tool on both projects: 39 and 2, 2 and 12 (Element X's other two are in a `build.gradle.kts`),
0 and 2, 1 and 0, 0 and 3; no over-reports. What the misses in their fixtures need: smart casts,
a type parameter's bounds, members of a `vararg` parameter, and typealias or Java constructors
written with their package.

| The sixteen rules, of the real detekt's findings | Fixtures | Element X | HomeSafe |
|---|---|---|---|
| Decided | 1,059 of 1,151 | 1,465 of 1,549 | 2,348 of 2,437 outside the files of one target |
| Over-reports | 0 | 0 | 0 |

The resolver now infers a generic call's type arguments from its arguments, lambda results and
an expected type it can read, gives scope functions' lambdas their receivers, and types `if`,
`when`, `try`, elvis and indexing expressions; resolving every call and lambda costs 0 to 10%
more than before it did. What is left to the real tool needs smart casts, the most specific of
several fitting overloads, callable references, delegated properties, or a declaration the
resolver does not look for yet. HomeSafe's other findings are in `*.ios.kt` and
`*.desktop.kt`, where an oracle run over all targets at once cannot resolve the classes each
target declares.

The real detekt with all 102 rules on, each with its default options, reports 5,600 findings
on Element X and 25,400 on HomeSafe (inflated by the per-target files), from 64 of the rules.
By count the largest are rules that are off by default and need a resolved call or an
expression's type: UnnamedParameterUse, NamedArguments, BooleanPropertyNaming, MissingUseCall,
LongParameterList. Of the references-only ones still to port,
UnusedPrivateFunction and UnusedImport fire most. UnnecessarySafeCall and the other
nullability rules of #17 wait for layer 6.

**Lint on the resolver (2026-12-04): the bridge, and the first check.** A lint check can now
ask for the second pass (`LintCheck::sem_node`, `sem_file`) and gets
`rules::lint::types::Typed`: the same resolver, the declarations a call can mean, the
annotations around one as lint's `AnnotationHandler` lists them (method and what it overrides,
class and supertypes, outer classes, file, package), the parameter an argument is passed for,
what a lambda is typed as returning, and lint's API database. How a check is ported on it is in
`docs/PORTING-LINT.md` ("A check that needs types"). Underneath, in `src/classpath/`:

- annotations of library declarations from class files (visible and invisible, on classes,
  methods, fields and parameters, with values, defaults and constants) and from external
  annotations (the SDK's `data/annotations.zip`, an AAR's `annotations.zip`), answered through
  the library cache. Checked against `javap -v`: 556 classes, 6,999 annotations, none differ.
- lint's API database (`api-versions.xml`) compiled into a file of greenlight's own, with
  `ApiLookup`'s answers for a class, a method, a field and a cast. Checked against lint's
  `ApiLookup` itself on three platforms: 771,897 answers, none differ. 6.0 MB of XML becomes
  2.7 MB in about 120 ms once; a run that asks a dozen questions then reads 15 KB.
- the names within reach of some annotations, listed once per classpath by reading every
  class file once and kept with the library cache, so that a check passes most calls by
  without resolving them.

The oracle is the real lint 9.6 through `tools/lint/oracle.sh`, on fixtures in
`tests/fixtures/lint-types`. Ported on it: `CheckResultDetector` (CheckResult and
UseCheckPermission).

| CheckResult and UseCheckPermission, of the real lint's findings | Fixtures (4 cases) | The 4,462-file project | The 1,273-file project |
|---|---|---|---|
| Decided | 137 of 144 | 0 of 0 | 0 of 0 |
| Over-reports | 0 | 0 | 0 |

The seven left to lint: four calls on a Java getter read as a property (`applicationContext`,
which the resolver does not resolve yet), a callable reference and a property read used as
statements, and a lambda whose `Unit` result comes from the type expected of the call around
it. In test sources the check is silent: lint's `expectsSideEffect` is not ported. With the
check on by default a run is slower: 13 ms on the larger project and 17 ms on the smaller in
one measurement (best of 9: 668 to 681 ms and 266 to 283 ms), 56 ms and 32 ms in another
under heavier load (best of 7: 750 to 806 ms and 278 to 310 ms); the machine was busy both
times, so the figure wants measuring again on a quiet one. With the two issues turned off by
a `lint.xml` the run costs what it did before (944 against 945 ms, 347 against 350 ms). The
first run on a new classpath lists the annotated names, 1.5 s and 0.5 s. The library cache grows from 7.5 to 8.4 MB and from 2.9
to 3.7 MB.

Still to port from the first batch of #18: Range, WrongConstant, RestrictedApi and
VisibleForTests. What they need beyond the bridge: constant values of arguments (lint's
`ConstantEvaluator`) for Range; typedefs, which for androidx live only in AARs'
`annotations.zip` (the project model lists the AARs' transformed jars today, not the AARs),
and constants followed through local variables for WrongConstant; the using module's Maven
group for RestrictedApi's library-group scopes; whether the using code is itself test code or
`@VisibleForTesting`, which the bridge has, for VisibleForTests.

**Flow typing (layer 6, 2026-12-04).** `src/sem/flow.rs` walks a function's body once, when a
rule first asks about it, and answers three questions for a place in it: the type of a name
there with smart casts applied, whether the value can be `null` (not null, nullable, platform,
unknown), and whether the place is reached (`Sem::flow_type`, `Sem::reach`). It follows the
compiler's own rules as the real detekt's reports show them: which values are stable, what a
condition, `!!`, `as`, `is`, `?.`, `?:`, an assignment, a loop, `try`, a `when`, a jump and a
call of type `Nothing` leave known, the standard library's contracts, lambdas called in place,
local classes and object expressions, and what a `val` says about the value it was made from.
Where it cannot tell what the compiler knows, the answer is unknown. Four rules read it:
UnreachableCode, UnnecessarySafeCall, UnnecessaryNotNullOperator and
UnsafeCallOnNullableType.

| The four rules, of the real detekt's findings | Fixtures | First project | Second project, outside the files of one target |
|---|---|---|---|
| UnreachableCode | 229 of 241 | 0 of 5 | 0 of 11 |
| UnnecessarySafeCall | 72 of 78 | 11 of 11 | 0 of 4 |
| UnnecessaryNotNullOperator | 362 of 446 | none to find | 1 of 3 |
| UnsafeCallOnNullableType | 306 of 365 | none to find | 41 of 81 |
| Over-reports | 0 | 0 | 0 |

The projects' unreachable code is all in places where the oracle's compiler could not resolve
a name (generated resources, a class declared once per target) and took what followed for
dead; greenlight says unknown there. The other misses need a type the resolver does not infer
yet (a property without a declared type in another file, the parameter of a lambda given to a
call with a lambda before it, an operator of a class's own). The sixteen earlier rules' misses
are where they were: none of them was waiting for a smart cast alone (the ones that involve
one also need the most specific of several fitting overloads). UnsafeCast is not ported: it
needs the compiler's rules for a cast that can never succeed.

**Flow typing's cost (2026-12-05, open).** Measured on Element X, release build, 4 cores, a
default run (flow rules on, as in detekt's defaults), with no classpath (library types unknown):

| | main | with flow typing |
|---|---|---|
| Whole run, median of 9 (three rounds) | 858 to 898 ms | 933 to 942 ms (about 5 to 10% slower) |
| Second pass, wall | 175 ms | 199 ms |
| Rules and resolver, summed over threads | 543 ms | 658 ms (+21%) |
| Calls resolved | 57,360 | 75,352 |
| Findings | 9,659 | the same, byte for byte |

The walk resolves every call of a body it enters, so the cost is in calls asked about that no
rule needed before (about 18,000 more). Not measured yet: the same with Element X's classpath,
where more calls resolve and more bodies may hold a call of type `Nothing` (the plan's earlier
figures were taken with it), and HomeSafe; and which of the four rules the extra calls come
from. Ideas, none tried yet: the shared resolution of round 4's wave 2 (each call resolved once,
whichever rule or walk asks), and walking a body only from the first place that can be dead or
narrowed rather than from its start. A file with a syntax error gets no flow
answers at all: the compiler's recovery is not this parser's.

**Six more rules on the resolver and flow typing (round 4, wave 2).** Against the real detekt
(2.0.0-alpha.7, full analysis), on detekt's own test cases and cases of our own for every
reading that was not certain:

| Rule | Fixture, of the real detekt's findings | Over-reports | What the misses need |
|---|---|---|---|
| UselessCallOnNotNull | 16 of 16 | 0 | |
| MapGetWithNotNullAssertionOperator | 6 of 10 | 0 | Java's `LinkedHashMap.get(Object)` seen as `Map.get(key: K)` |
| HasPlatformType | 19 of 22 | 0 | a delegate's type (`by lazy`); an override's visibility |
| UnusedUnaryOperator | 10 of 11 | 0 | the last statement of a lambda whose result is `Unit` |
| UnreachableCatchBlock | 11 of 11 | 0 | |
| IgnoredReturnValue | 38 of 42 | 0 | a callee's annotations in another file (stubs hold none), a parenthesized statement, `run label@{ return@label … }`, one Flow call through a lambda |

Readings the oracle settled: UnusedUnaryOperator reports a sign only before an `Int` literal
(K2 folds it; on `- 3L`, `- 3.0` or a variable it calls `unaryMinus`, and detekt reports
nothing); IgnoredReturnValue matches `returnValueTypes` against a class type only (not a Java
method's flexible type, not `suspend () -> Unit`, which is `SuspendFunction0`). IgnoredReturnValue
reads a callee's annotations only for a function declared in the same file, or a function of
`kotlin.*` or `kotlinx.coroutines.*` with the default `ignoreReturnValueAnnotations`; any other
callee is left alone, since an ignoring annotation could be on it.

Cost on Element X (4 cores, no classpath, findings unchanged): the second pass's wall time,
median of seven, 193 ms on main and 238 ms with flow typing and these six. Run alone,
IgnoredReturnValue asks 74,000 calls (it must resolve every call whose value is not used before
it can tell) and UnreachableCode 7,600; the other five under 6,000 each. The shared resolution
of wave 2 is the first thing to try for both.

The layers, each usable by rules as soon as it lands:

1. **Two-pass engine.** Pass one is today's, plus a stub per file (package, imports, classes
   with supertypes and type parameters, members with their declared signatures, typealiases,
   extension receivers, annotations), written to the per-thread buffers the facts already use.
   The join builds a symbol table keyed by qualified name, with the module graph (the
   `GRADLE_DEPENDENCY` facts, then the model) deciding what each module sees. Pass two runs the
   semantic rules over each file in parallel, through a new hook that receives a `Sem` handle.
   Whether pass two keeps pass one's trees or parses again is decided in the spike by
   measurement (Element X already uses 262 MB).
2. **Library index (#14).** Readers for zip (with inflate), class files (signatures,
   annotations, inner classes) and `@kotlin.Metadata` (nullability, extensions, `suspend`,
   defaults, top-level functions, typealiases, `.kotlin_module`), and for AARs (`classes.jar`,
   `R.txt`, `public.txt`, manifest). The SDK needs `android.jar` plus its external annotations
   (`data/annotations.zip`: nullability, `@IntDef`, `@RequiresPermission`) and
   `api-versions.xml`. Each artifact compiles once to a memory-mapped index under the user cache
   directory, keyed by content hash, looked up by name hash without parsing. The first run after
   a dependency change pays seconds; CI caches the directory next to its Gradle cache. All
   written in the crate, which keeps it dependency-free.
3. **Symbols:** scopes, imports (explicit, star, alias, default), same package, nested and
   inherited members, companions.
4. **Declared types and the hierarchy:** literals, constructors, declared and Java platform
   types, typealiases, the supertype closure, annotations of a symbol, constant values.
5. **Calls:** overload choice, member against extension, receivers (implicit `this`, scope
   functions, extension lambdas), generic substitution and the common inference, lambdas with
   expected types, SAM, operators, delegation, destructuring, synthetic Java properties.
6. **Flow:** smart casts, the standard library's contracts, definite assignment, reachability,
   "is the value used".
7. **The compiler's diagnostics** the five detekt rules read, reproduced exactly.

Generated code is its own item: `R`, `BuildConfig` and view binding classes can be derived from
resources and the model. Classes generated by KSP or kapt (Hilt, Room, Moshi) are not on disk
without a build, so references to them are `Unknown`.

**Rule ports follow the layers**, each against the real tool run with a real classpath, in the
priority order #17 and #18 give:

- After 3: the references-only detekt rules (this closes #8).
- After 4 and 5: the call and type rules of #17; of #18, SetTextI18n, CheckResult, the
  annotation-driven checks (ResourceType, Range, WrongConstant, RestrictedApi, VisibleForTests,
  WrongThread), NewApi and InlinedApi on the API database with the `VersionChecks` walk `api.rs`
  already has, and MissingPermission (CLI in #84, Gradle manifest half via `.greenlight/model`
  library manifests in #86).
- Alongside: replace the undecided branches of the roughly 70 existing lint ports that have
  them with `Sem` queries. This is probably the cheapest recall gain in the whole plan.
- After 6 and 7: the flow and diagnostic rules.
- **#19 second half:** the bytecode checks over library `classes.jar` use the class reader from
  layer 2. Checks that need the project's own compiled classes are decided from source where
  possible and documented as deep tier otherwise.
- **#26 (done, #113):** a `Detector`-shaped and a `Rule`-shaped API over the same hooks, with `Sem` for "does
  this call resolve to X" and "is this a subtype of Y", parity for custom ids through the import,
  and three worked examples. The syntactic half can ship before the resolver.

**The port checklists (#41 to #50).** #17 and #18 are split by rule set into ten issues, one
checkbox per rule; their checkboxes have not been ticked as rules merged. Where they stand after
#80–#125 and #64: a rule counts as ported when `greenlight rules` lists it as
implemented, and as left when `greenlight rules --unported` lists it, under the inventory or a
detector's `UNPORTED` (every rule of the ten is in exactly one of the two). What the rest need is
a lead from triage, to confirm against each tool's sources when the rule is ported.

| Issue | Rules | Ported | Left | What the rest need |
|---|---|---|---|---|
| #41 detekt potential-bugs | 23 | 23 | 0 | **Complete.** The compiler diagnostics (layer 7) last: `UnsafeCast` (Batch 3) and `Deprecation` (its certain subset; the rest in `docs/KNOWN-GAPS.md`) |
| #42 detekt standard-library | 24 | 24 | 0 | **Complete (24/24 ported, 0 remaining in `rules --unported` via #123).** |
| #43 detekt style | 27 | 27 | 0 | **Complete (27/27 ported, 0 remaining in `rules --unported` via #124 and #125).** |
| #44 detekt coroutines, exceptions, naming, complexity, performance | 19 | 19 | 0 | **Complete (19/19 ported, 0 remaining in `rules --unported` via #123).** |
| #45 lint Correctness | 50 | 50 | 0 | All `lint 8.9.0`-supported `#45` checks now ported: MissingPermission (#84, #86), MissingSuperCall/EmptySuperCall (#90), PrivateApiDetector (#92), DeprecatedSinceApi..RequiresFeature (#93), DefaultEncoding..ValidFragment (#95), InnerclassSeparator (#100), ObjectAnimatorBinding (#101), ApplySharedPref/CommitPrefEdits/CommitTransaction (#102), Registered/Slices/ViewBindingType/WebViewApiAvailability/WrongThreadInterprocedural (#103), and HalfFloat/AppCompatMethod/DiffUtilEquals/OnClick (#104). `Immutable` is partially ported against the lint 9.6 oracle (non-final fields, field types that are certainly mutable, classes extending an `@Immutable` interface; 201 of 214 fixture findings). The other checks of this row (`GuardedBy`, `MemberExtensionConflict`, `MissingExplicitUriGrant`, `ReflectionAnnotation`, `StaticInitializerThreadConstraint`, `ThreadConstraint`) live only in `lint 9.6` (`lint-checks:32.6.0-alpha02`) and are absent from `lint 8.9.0`. Since ported against lint 9.6: `MissingExplicitUriGrant`, `ThreadConstraint`, `StaticInitializerThreadConstraint` (#144) `MemberExtensionConflict`, `GuardedBy` and `ReflectionAnnotation` (their certain subsets, `docs/KNOWN-GAPS.md`) |
| #46 lint Security, Performance, Accessibility | 19 | 17 | 2 | StaticFieldLeak (#85), JavascriptInterface/ExportedPreferenceActivity (#87), ClickableViewAccessibility (#88), Intent..Notification (#94), AccessibilityScrollActions/AnimatorKeep/SyntheticAccessor/UnsafeIntentLaunch (#101), and Recycle/Wakelock/WakelockTimeout (#102). Remaining 2: `NotificationTrampoline` (Java-receiver-only under lint 8.9.0 `PsiBinaryFile`) and `CompileTimeConstant` (lint 9.6 only, absent from `lint 8.9.0`) |
| #47 lint Compose and Navigation | 29 | 17 | 12 | StateFlowValueCalledInComposition and FlowOperatorInvokedInComposition (#91), WrongNavigateRouteType and WrongStartDestinationType (#108), LaunchDuringComposition/LifecycleCurrentStateInComposition/ViewModelConstructorInComposable/ConflictingOnColor/ConstantContentStateKeyInItemsCall (#110), and ModifierFactory*/UnnecessaryComposedModifier/MultipleAwaitPointerEventScopes/SuspiciousModifierThen/ConfigurationScreenWidthHeight/UnusedBoxWithConstraintsScope/TextFieldBufferInternalAppend (#111). Remaining 12: 11 Compose runtime type checks claimed (`compose_runtime.rs`) + `ContextCastToActivity` (measured silent with activity-compose 1.13.0) |
| #48 lint AndroidX | 24 | 22 | 2 | #82, #86, #88, #90, plus Wave 3 PRs #106–#108 (Fragment*, UseRequireInsteadOfGet, DetachAndAttachSameFragment, InvalidFragmentVersionForActivityResult, BadConfigurationProvider, IdleBatteryChargingConstraints, RemoveWorkManagerInitializer, SpecifyForegroundServiceType, SpecifyJobSchedulerIdRange, UseRxSetProgress2, PendingBindings, UseSupportActionBar, UnsafeLifecycleWhenUsage, NullSafeMutableLiveData, UnsafeOptInUsageWarning, MissingSerializableAnnotation, MissingKeepAnnotation). Remaining 2: `BadPeriodicWorkRequestEnqueue` (upstream `work-runtime 2.12.0` reports on `WorkManager.class` outside project) and `KtxExtensionAvailable` (requires online Google Maven index) |
| #49 lint platform APIs and SDK levels | 29 | 28 | 1 | All feasible checks ported (#81, #86, #87, #88, #93, #96, #100, plus `DontUseAccessibilityNodeInfoGetText` in #107). Since ported against lint 9.6: `WrongSdkInt` (#144) and `InstantAppCall`. Remaining 1: `FindViewByIdCast` (Java-only under lint 8.9.0 `Lint.getLanguageLevel`) |
| #50 lint Wear, build, lint-implementation | 19 | 18 | 1 | WatchFaceForAndroidX (#88), WearableActionDuplicate and WearableConfigurationAction (#90), Wave 4 Part A #112 (NioDesugaring, WearRecents, KotlincFE10, UastImplementation, LintImplDollarEscapes, LintImplUseUast, LintImplPsiEquals, LintDocExample), Wave 4 Part B #116 (DuplicatePlatformClasses, GradleCompatible, KaptUsageInsteadOfKsp, WearableBindListener), `SimilarGradleDependency` (on the version catalogs, against lint 9.6), `CoreLibDesugaringV1` (against lint 9.6 via `./gradlew lint`) and `UElementAsPsi` (on by default in lint 9.6; measured with `tools/lint/oracle-jdk.sh`). Remaining 1: `GlobalOptionInConsumerRules` (reports mostly at AAR `proguard.txt` files in the Gradle transform cache or at catalog entries; see `docs/CI-PARITY-PLAN.md` B1.2) |

The questions asked in their triage, as this plan answers them now:

- **Split:** the issues stay checklists; each PR takes a batch of rules that share a need, as
  rounds 3 and 4 did, and ticks its boxes.
- **Flow typing first (#41):** done, layer 6. UnsafeCast and Deprecation, layer 7, are ported.
- **The lint to `Sem` bridge and an oracle for lint type fixtures (#45, #46, #48, #49):** built in
  round 3 (#55): `rules::lint::types::Typed`, `tools/lint/oracle.sh`, `docs/PORTING-LINT.md`.
- **The API database (#49):** read from the SDK's `api-versions.xml` since #55; NewApi, InlinedApi
  and UnusedAttribute on it since #67.
- **Java call sites (#45 to #50):** Java is out of scope (track J). Ports are Kotlin only and stay
  silent on Java; the misses go in `docs/KNOWN-GAPS.md`.
- **MissingPermission (#45):** merged in #84 (CLI layout) and completed for Gradle projects in #86
  via `.greenlight/model` library AAR manifests (#16, track M).
- **The oracle's detekt version (#42):** type fixtures use alpha.7; the issues' counts came from
  alpha.5. Where a rule's behaviour differs between them, #33 decides.
- **Still open:** hidden-API lists (`private-apis.txt`) for `PrivateApiDetector` (#45) are now
  read lazily at run time from the installed SDK's `tools.lint-checks.jar` (or
  `GREENLIGHT_LINT_CHECKS_JAR`), and `DeprecatedSinceApi` reads
  `@androidx.annotation.DeprecatedSinceApi` directly via `Typed`; whether WebView's tables are
  read the same way or generated into the crate (#45), and whether making fixtures may fetch
  AndroidX artifacts from Google's Maven repository at development time only or must use the
  local Gradle cache (#48), remain open.

### Track J: Java (#15)

Out of scope for now (decided 2026-12-05): greenlight does not read a project's Java sources for
detekt, lint or ktlint. A declarations parser was built in round 4 and is kept on a branch, not
merged; whether the real detekt CLI resolves a project's Java sources at all was left unsettled.
Java declared in libraries is read from class files as before.

## How fidelity is kept

The existing bar stays: fixtures with the real tool's output, parity on the oracle projects,
adversarial passes. Three additions:

- **`sem-parity`.** A dump tool on the Kotlin Analysis API (same version detekt embeds) prints
  every reference's target and every expression's type for a project. greenlight's answers are
  compared: a known answer that differs is a bug and must be zero; the unknown rate is tracked
  per layer and driven down. This tests the resolver itself, apart from any rule.
- **Decided rate per rule** in `parity`: the share of the real tool's findings made natively. An
  over-report blocks a release; a low decided rate is only a to-do.
- **`greenlight explain FILE:LINE`**: what a query resolved to, or why it is unknown.

## Order

1. Now, in parallel: track W, track K steps 1 to 4, track M's model dump, track T's spike.
2. If the spike holds: layers 1 to 4, then the first rule ports.
3. ktlint fix mode; layer 5 and the bulk of #17 and #18; the lint upgrade pass.
4. Layers 6 and 7, #26, the manifest merger.

The priorities at the top come before this order: the merged manifest, step 4 here, moves ahead
of the remaining type rules.

This matches the order in #27 except that ktlint and track W start at once instead of waiting on
the resolver, since nothing in them depends on it.

## Risks

- **Kotlin inference is the long tail.** Complex generic inference, builder inference and
  overload ambiguity will stay `Unknown` for a long time, and reproducing the compiler's
  diagnostics exactly (layer 7) depends on the project's compiler version. The design keeps this
  honest through the import, but #27's goal of no Gradle job at all holds only for projects
  whose gated rules reach a decided rate near 100%. That cannot be promised before the spike.
- **Generated code** (KSP, kapt) is invisible without a build.
- **A stale model** means lower recall until CI regenerates it.
- **detekt 2.0 is still alpha** and its type rules move between alphas (#1, #2, #33).
- **The README's "no cache" claim changes:** library indexes and the model file are cached.
  Sources are not. (Done for the libraries; the README says so.)
- **Memory** if pass two keeps every tree.

## Issue coverage

| Issue | Where |
|---|---|
| #13 type resolution | Track T, layers 1 and 3 to 7; per-file source cache deferred (speed rule 4) |
| #14 library and SDK types | Track T layer 2; classpath from track M |
| #15 Java | Track J; out of scope for now |
| #16 AGP model | Track M; library AAR manifests in `#86`; `placeholder`/`res-value`/`build-config-field` in `#120`; cross-module resources by compile classpath (SpUsage, NegativeMargin, AppLinksValid) |
| #17 detekt type rules | Done: Track T rule ports, 102/102 (`#121`, `#123`–`#125`, then `UnsafeCast` and `Deprecation`) |
| #18 lint resolved checks | Track T rule ports (`#78`–`#120`), plus upgrade of partial ports |
| #19 binary and bytecode | Track W (headers, sizes, Cordova `#120`); track T layer 2 (bytecode) |
| #20 source-decidable lint | Track W |
| #21 lint DSL options, severity gate | Track W (`<option>` done in `#120`); convention-plugin model dump remains |
| #22 ktlint | Track K steps 1 to 5 (check mode complete) |
| #23 autofix | Track K step 6 (`82/101` standard ktlint fixers done `#68`–`#134`); lint safe quick fixes started (`fix --lint`: `DisableBaselineAlignment`); detekt has none to port; SARIF `fixes` waits on more lint fixes |
| #24 per-file-set detekt config | Track W; done (round 3) |
| #25 baseline import | Track W |
| #26 Detector and Rule shaped API | Track T, last item; done (`#113`, closed) |
| #33 alpha.5 rule behaviour | Track W; done (`#92`) |
| #35 MissingClass and `include` | Track W; done (`#92`) |
| #41 to #44 detekt type rules by rule set | `#42`, `#43`, `#44` closed (100%); `#41` 21/23 ported (`#121`) |
| #45 to #50 lint type checks by category | Track T, "The port checklists" (all `lint 8.9.0`-verifiable non-claimed checks done `#81`–`#116`) |
| #6, #8 | Closed along the way by track J step 1 and track T layer 3 |
| #34 calls in lambdas with receivers | Closed: the resolver gives scope functions' lambdas their receivers |
| #36 to #40 ktlint rule groups | Closed with #22 (track K) |
| #1 to #5, #7, #9 | Closed before this plan was written |
