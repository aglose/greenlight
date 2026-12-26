//! lint's `ServiceCastDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ServiceCastDetector.kt`.
//! Issues:
//! - ServiceCast: Wrong system service casts (kotlin-syntactic)
//! - WifiManagerLeak: WifiManager Leak (kotlin-semantic)
//! - WifiManagerPotentialLeak: WifiManager Potential Leak (kotlin-semantic)
//!
//! Ported for Kotlin (greenlight does not parse Java). lint looks at every one-argument call named
//! `getSystemService` whose argument is a reference to a field, and goes by the field's name.
//!
//! ServiceCast: the argument is `Context.X`, `X` imported from `android.content.Context`, or a
//! bare `X` naming one of the service constants that is not a local variable or parameter (in a
//! `Context` subclass it is the inherited field). The cast's type is compared by name, as lint
//! compares `canonicalText`: by its import when it has one, written out in full, or declared in
//! this file; a cast to the expected class's simple name that none of these places (star import,
//! another file of the package) is left alone. Kotlin's `Any` is `java.lang.Object`; casts to
//! other built-in types (whose Java names differ) and to generic types are not reported.
//!
//! WifiManagerLeak / WifiManagerPotentialLeak (only below API 24): decided where the receiver
//! says what lint resolves: a call (`requireActivity().getSystemService(…)`), a parameter or a
//! property or local variable whose declared type is `Context`, `Application` or a framework
//! `Activity`/`Service`/wrapper class, a local initialized from one of those. Not decided: an
//! implicit or `this` receiver (whether the class is an `Activity` or `Application` takes its
//! supertypes), a property reached through another object (`binding.context`), other declared
//! types (whose supertypes are not in the file), `var` locals (lint follows the last
//! assignment).

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_args, call_start, declared_type, names_class, qualified_parent_or_this, receiver, resolve, type_name};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static SERVICE_CAST: RuleMeta = RuleMeta {
    id: "ServiceCast",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static WIFI_MANAGER_LEAK: RuleMeta = RuleMeta {
    id: "WifiManagerLeak",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static WIFI_MANAGER_POTENTIAL_LEAK: RuleMeta = RuleMeta {
    id: "WifiManagerPotentialLeak",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SERVICE_CAST, &WIFI_MANAGER_LEAK, &WIFI_MANAGER_POTENTIAL_LEAK];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const CONTEXT: &str = "android.content.Context";

pub struct Check {
    min_sdk: u32,
}

impl Default for Check {
    fn default() -> Self {
        Check { min_sdk: 1 }
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.min_sdk = cfg.min_sdk;
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"getSystemService")
    }

    fn node(&self, f: &KtFile, call: u32, out: &mut Sink) {
        if callee_name(f, call) != self.call_name() {
            return;
        }
        let args = call_args(f, call);
        if args.len() != 1 {
            return;
        }
        let Some(name) = service_field(f, args[0]) else { return };
        let times = uast_visits(f, call);
        if name == b"WIFI_SERVICE" && self.min_sdk < 24 {
            check_wifi(f, call, times, out);
        }
        let Some(cast) = up(f, qualified_parent_or_this(f, call)).filter(|&c| f.tree.k(c) == K::BinaryWithType && matches!(f.op_kind(c), T::As | T::AsSafe)) else {
            return;
        };
        let Some(expected) = expected_type(name) else { return };
        let Some(ty) = f.tree.child(cast, K::TypeReference) else { return };
        let Some(msg) = cast_message(f, ty, name, expected) else { return };
        for _ in 0..times {
            out.report(&SERVICE_CAST, call, f.span(cast).0, msg.clone());
        }
    }
}

fn up(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n)?;
    while f.tree.k(p) == K::Parenthesized {
        p = f.tree.parent_of(p)?;
    }
    Some(p)
}

/// The name of the field the argument refers to, when it is one.
fn service_field<'a>(f: &KtFile<'a>, arg: u32) -> Option<&'a [u8]> {
    let a = deparenthesize(f, arg);
    match f.tree.k(a) {
        K::DotQualified => {
            let (r, s) = qualified_parts(f, a)?;
            (f.tree.k(s) == K::NameRef && names_class(f, r, CONTEXT)).then(|| f.text(s))
        }
        K::NameRef => {
            let text = f.text(a);
            if let Some(path) = imported(f, text) {
                let (class, field) = split_last(path);
                return (class == CONTEXT.as_bytes()).then_some(field);
            }
            // Not imported: in a `Context` subclass, the inherited constant. A local variable or
            // parameter of that name is not a field.
            if expected_type(text).is_none() {
                return None;
            }
            match resolve(f, a) {
                None => Some(text),
                Some(_) => None,
            }
        }
        _ => None,
    }
}

fn split_last(path: &[u8]) -> (&[u8], &[u8]) {
    match path.iter().rposition(|&b| b == b'.') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => (&path[..0], path),
    }
}

/// The ServiceCast message for a cast to `ty`, if lint reports it.
fn cast_message(f: &KtFile, ty: u32, name: &[u8], expected: &str) -> Option<String> {
    let (text, simple) = type_name(f, ty)?;
    let name = String::from_utf8_lossy(name);
    let (_, expected_simple) = expected.rsplit_once('.').unwrap();
    // The cast type's canonical (fully qualified) name, where the source says it.
    let cast: Option<String> = if !simple {
        // Written out in full; `Outer.Inner` (a nested class of an imported one) is not decided.
        if text.first().is_some_and(|c| c.is_ascii_uppercase()) {
            return None;
        }
        Some(String::from_utf8_lossy(text).into_owned())
    } else if let Some(path) = imported(f, text) {
        Some(String::from_utf8_lossy(path).into_owned())
    } else if text == b"Any" {
        Some("java.lang.Object".to_string())
    } else if is_kotlin_mapped(text) || is_typealias_here(f, text) {
        return None;
    } else if let Some(fq) = declared_here(f, text) {
        Some(fq)
    } else {
        None
    };
    match cast {
        Some(cast_type) => {
            if cast_type == expected {
                return None;
            }
            if is_clipboard(&cast_type) && is_clipboard(expected) {
                return None;
            }
            let actual = cast_type.rsplit('.').next().unwrap();
            if actual == expected_simple {
                Some(format!("Suspicious cast to `{cast_type}` for a `{name}`: expected `{expected}`"))
            } else {
                Some(format!("Suspicious cast to `{actual}` for a `{name}`: expected `{expected_simple}`"))
            }
        }
        // Its simple name differs: whatever its package, lint reports it by that name.
        None if text != expected_simple.as_bytes() => {
            Some(format!("Suspicious cast to `{}` for a `{name}`: expected `{expected_simple}`", String::from_utf8_lossy(text)))
        }
        // The expected class's name, from a star import or another file of the package: not
        // decided.
        None => None,
    }
}

fn is_typealias_here(f: &KtFile, name: &[u8]) -> bool {
    f.tree.children(0).any(|d| f.tree.k(d) == K::TypeAlias && f.name(d) == Some(name))
}

/// The fully qualified name of a top-level class of this file with this name.
fn declared_here(f: &KtFile, name: &[u8]) -> Option<String> {
    let found = f.tree.children(0).any(|d| matches!(f.tree.k(d), K::Class | K::ObjectDeclaration) && f.name(d) == Some(name));
    if !found {
        return None;
    }
    let pkg = package_name(f);
    let name = String::from_utf8_lossy(name);
    Some(if pkg.is_empty() { name.into_owned() } else { format!("{}.{name}", String::from_utf8_lossy(pkg)) })
}

/// Kotlin types whose Java name differs from the Kotlin one (`Int` is `int` or
/// `java.lang.Integer`, `MutableList` is `java.util.List`, …).
fn is_kotlin_mapped(name: &[u8]) -> bool {
    matches!(name, b"Int" | b"Long" | b"Short" | b"Byte" | b"Double" | b"Float" | b"Char" | b"Boolean" | b"Unit" | b"Nothing")
        || name.starts_with(b"Mutable")
        || (name.ends_with(b"Array") && name.len() > 5)
}

fn is_clipboard(cls: &str) -> bool {
    cls == "android.content.ClipboardManager" || cls == "android.text.ClipboardManager"
}

#[derive(Clone, Copy, PartialEq)]
enum Leak {
    /// Not reported.
    None,
    /// lint follows the value further (a local variable whose type rules nothing out).
    Continue,
    Leak,
    Potential,
    /// lint's answer depends on what the source does not say.
    Unknown,
}

/// `checkWifiService`, where the receiver decides it.
fn check_wifi(f: &KtFile, call: u32, times: u32, out: &mut Sink) {
    let Some(recv) = receiver(f, call) else { return };
    let verdict = context_reference(f, recv, 0);
    let issue = match verdict {
        Leak::Leak => &WIFI_MANAGER_LEAK,
        Leak::Potential => &WIFI_MANAGER_POTENTIAL_LEAK,
        _ => return,
    };
    let q = String::from_utf8_lossy(f.text(recv));
    let msg = format!("The WIFI_SERVICE must be looked up on the Application context or memory will leak on devices < Android N. Try changing `{q}` to `{q}.getApplicationContext()`");
    for _ in 0..times {
        out.report(issue, call, call_start(f, call), msg.clone());
    }
}

/// `checkContextReference` (and, for a receiver whose type is known, the `Activity` test lint
/// makes first on the resolved `getSystemService`).
fn context_reference(f: &KtFile, e: u32, depth: u32) -> Leak {
    if depth > 8 {
        return Leak::Unknown;
    }
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::Call => call_verdict(f, e),
        K::DotQualified | K::SafeQualified => {
            let Some((_, s)) = qualified_parts(f, e) else { return Leak::Unknown };
            match f.tree.k(s) {
                K::Call => call_verdict(f, s),
                // A synthetic property: `ctx.applicationContext` is `getApplicationContext()`.
                K::NameRef if f.text(s) == b"applicationContext" => Leak::None,
                _ => Leak::Unknown,
            }
        }
        K::NameRef => {
            let Some(d) = resolve(f, e) else { return Leak::Unknown };
            match f.tree.k(d) {
                K::ValueParameter => match declared_type(f, d) {
                    Some(t) => type_verdict(f, t, true),
                    None => Leak::Unknown,
                },
                K::Property if !is_local(f, d) => {
                    let Some(t) = declared_type(f, d) else { return Leak::Unknown };
                    // A private property with no accessors, or a `@JvmField`, is a field; any
                    // other resolves to its getter, which lint does not follow (only its type's
                    // `Activity` test applies).
                    let field = (f.has_modifier(d, Soft::Private) && f.tree.child(d, K::PropertyAccessor).is_none()) || f.has_annotation(d, &[b"JvmField"]);
                    let v = type_verdict(f, t, true);
                    match (field, v) {
                        (true, v) => v,
                        (false, Leak::Leak) if is_activity(f, t) => Leak::Leak,
                        (false, Leak::Unknown) => Leak::Unknown,
                        (false, _) => Leak::None,
                    }
                }
                K::Property => {
                    if f.own_token(d, T::Val).is_none() || f.tree.child(d, K::PropertyDelegate).is_some() {
                        return Leak::Unknown;
                    }
                    let init = f.tree.children(d).skip_while(|&c| Some(c) != f.name_node(d)).skip(1).find(|&c| !matches!(f.tree.k(c), K::TypeReference | K::TypeConstraintList));
                    if let Some(t) = declared_type(f, d) {
                        match type_verdict(f, t, false) {
                            Leak::Continue => {}
                            v => return v,
                        }
                    }
                    match init {
                        Some(i) => match context_reference(f, i, depth + 1) {
                            Leak::Continue => Leak::None,
                            v => v,
                        },
                        None => Leak::Unknown,
                    }
                }
                _ => Leak::Unknown,
            }
        }
        _ => Leak::Unknown,
    }
}

/// A receiver that is a call: a leak unless it is `getApplicationContext()` / `getApplication()`.
fn call_verdict(f: &KtFile, call: u32) -> Leak {
    match callee_name(f, call) {
        Some(b"getApplicationContext" | b"getApplication") => Leak::None,
        Some(_) => Leak::Leak,
        None => Leak::Unknown,
    }
}

/// `checkWifiContextType` for a declared type.
fn type_verdict(f: &KtFile, t: u32, flag_plain_context: bool) -> Leak {
    let Some((name, simple)) = type_name(f, t) else { return Leak::Unknown };
    let is = |fq: &str| if simple { refers_to(f, name, fq) } else { name == fq.as_bytes() };
    if is("android.app.Application") {
        return if flag_plain_context { Leak::None } else { Leak::Continue };
    }
    if is(CONTEXT) {
        return if flag_plain_context { Leak::Potential } else { Leak::Continue };
    }
    if NOT_APPLICATION.iter().any(|c| is(c)) {
        return Leak::Leak;
    }
    Leak::Unknown
}

fn is_activity(f: &KtFile, t: u32) -> bool {
    let Some((name, simple)) = type_name(f, t) else { return false };
    let is = |fq: &str| if simple { refers_to(f, name, fq) } else { name == fq.as_bytes() };
    ACTIVITIES.iter().any(|c| is(c))
}

/// Framework `Activity` classes: `getSystemService` resolves to `Activity`'s.
const ACTIVITIES: &[&str] = &["android.app.Activity", "android.app.ListActivity", "android.app.ExpandableListActivity", "android.app.NativeActivity"];

/// Framework `Context` classes that are not an `Application`.
const NOT_APPLICATION: &[&str] = &[
    "android.app.Activity",
    "android.app.ListActivity",
    "android.app.ExpandableListActivity",
    "android.app.NativeActivity",
    "android.app.Service",
    "android.app.IntentService",
    "android.content.ContextWrapper",
    "android.view.ContextThemeWrapper",
];

/// `getExpectedType`: the class a service constant's service is.
fn expected_type(value: &[u8]) -> Option<&'static str> {
    Some(match value {
        b"ACCESSIBILITY_SERVICE" => "android.view.accessibility.AccessibilityManager",
        b"ACCOUNT_SERVICE" => "android.accounts.AccountManager",
        b"ACTIVITY_SERVICE" => "android.app.ActivityManager",
        b"ALARM_SERVICE" => "android.app.AlarmManager",
        b"APPWIDGET_SERVICE" => "android.appwidget.AppWidgetManager",
        b"APP_OPS_SERVICE" => "android.app.AppOpsManager",
        b"APP_SEARCH_SERVICE" => "android.app.appsearch.AppSearchManager",
        b"AUDIO_SERVICE" => "android.media.AudioManager",
        b"BATTERY_SERVICE" => "android.os.BatteryManager",
        b"BIOMETRIC_SERVICE" => "android.hardware.biometrics.BiometricManager",
        b"BLOB_STORE_SERVICE" => "android.app.blob.BlobStoreManager",
        b"BLUETOOTH_SERVICE" => "android.bluetooth.BluetoothManager",
        b"CAMERA_SERVICE" => "android.hardware.camera2.CameraManager",
        b"CAPTIONING_SERVICE" => "android.view.accessibility.CaptioningManager",
        b"CARRIER_CONFIG_SERVICE" => "android.telephony.CarrierConfigManager",
        // also allow @Deprecated android.content.ClipboardManager, see is_clipboard
        b"CLIPBOARD_SERVICE" => "android.text.ClipboardManager",
        b"COMPANION_DEVICE_SERVICE" => "android.companion.CompanionDeviceManager",
        b"CONNECTIVITY_DIAGNOSTICS_SERVICE" => "android.net.ConnectivityDiagnosticsManager",
        b"CONNECTIVITY_SERVICE" => "android.net.ConnectivityManager",
        b"CONSUMER_IR_SERVICE" => "android.hardware.ConsumerIrManager",
        b"CONTACT_KEYS_SERVICE" => "android.provider.E2eeContactKeysManager",
        b"CREDENTIAL_SERVICE" => "android.credentials.CredentialManager",
        b"CROSS_PROFILE_APPS_SERVICE" => "android.content.pm.CrossProfileApps",
        b"DEVICE_LOCK_SERVICE" => "android.devicelock.DeviceLockManager",
        b"DEVICE_POLICY_SERVICE" => "android.app.admin.DevicePolicyManager",
        b"DISPLAY_HASH_SERVICE" => "android.view.displayhash.DisplayHashManager",
        b"DISPLAY_SERVICE" => "android.hardware.display.DisplayManager",
        b"DOMAIN_VERIFICATION_SERVICE" => "android.content.pm.verify.domain.DomainVerificationManager",
        b"DOWNLOAD_SERVICE" => "android.app.DownloadManager",
        b"DROPBOX_SERVICE" => "android.os.DropBoxManager",
        b"EUICC_SERVICE" => "android.telephony.euicc.EuiccManager",
        b"FILE_INTEGRITY_SERVICE" => "android.security.FileIntegrityManager",
        b"FINGERPRINT_SERVICE" => "android.hardware.fingerprint.FingerprintManager",
        b"GAME_SERVICE" => "android.app.GameManager",
        b"GRAMMATICAL_INFLECTION_SERVICE" => "android.app.GrammaticalInflectionManager",
        b"HARDWARE_PROPERTIES_SERVICE" => "android.os.HardwarePropertiesManager",
        b"HEALTHCONNECT_SERVICE" => "android.health.connect.HealthConnectManager",
        b"INPUT_METHOD_SERVICE" => "android.view.inputmethod.InputMethodManager",
        b"INPUT_SERVICE" => "android.hardware.input.InputManager",
        b"IPSEC_SERVICE" => "android.net.IpSecManager",
        b"JOB_SCHEDULER_SERVICE" => "android.app.job.JobScheduler",
        b"KEYGUARD_SERVICE" => "android.app.KeyguardManager",
        b"LAUNCHER_APPS_SERVICE" => "android.content.pm.LauncherApps",
        b"LAYOUT_INFLATER_SERVICE" => "android.view.LayoutInflater",
        b"LOCALE_SERVICE" => "android.app.LocaleManager",
        b"LOCATION_SERVICE" => "android.location.LocationManager",
        b"MEDIA_COMMUNICATION_SERVICE" => "android.media.MediaCommunicationManager",
        b"MEDIA_METRICS_SERVICE" => "android.media.metrics.MediaMetricsManager",
        b"MEDIA_PROJECTION_SERVICE" => "android.media.projection.MediaProjectionManager",
        b"MEDIA_ROUTER_SERVICE" => "android.media.MediaRouter",
        b"MEDIA_SESSION_SERVICE" => "android.media.session.MediaSessionManager",
        b"MIDI_SERVICE" => "android.media.midi.MidiManager",
        b"NETWORK_STATS_SERVICE" => "android.app.usage.NetworkStatsManager",
        b"NFC_SERVICE" => "android.nfc.NfcManager",
        b"NOTIFICATION_SERVICE" => "android.app.NotificationManager",
        b"NSD_SERVICE" => "android.net.nsd.NsdManager",
        b"OVERLAY_SERVICE" => "android.content.om.OverlayManager",
        b"PEOPLE_SERVICE" => "android.app.people.PeopleManager",
        b"PERFORMANCE_HINT_SERVICE" => "android.os.PerformanceHintManager",
        b"PERSISTENT_DATA_BLOCK_SERVICE" => "android.service.persistentdata.PersistentDataBlockManager",
        b"POWER_SERVICE" => "android.os.PowerManager",
        b"PRINT_SERVICE" => "android.print.PrintManager",
        b"PROFILING_SERVICE" => "android.os.ProfilingManager",
        b"RESTRICTIONS_SERVICE" => "android.content.RestrictionsManager",
        b"ROLE_SERVICE" => "android.app.role.RoleManager",
        b"SEARCH_SERVICE" => "android.app.SearchManager",
        b"SECURITY_STATE_SERVICE" => "android.os.SecurityStateManager",
        b"SENSOR_SERVICE" => "android.hardware.SensorManager",
        b"SHORTCUT_SERVICE" => "android.content.pm.ShortcutManager",
        b"STATUS_BAR_SERVICE" => "android.app.StatusBarManager",
        b"STORAGE_SERVICE" => "android.os.storage.StorageManager",
        b"STORAGE_STATS_SERVICE" => "android.app.usage.StorageStatsManager",
        b"SYSTEM_HEALTH_SERVICE" => "android.os.health.SystemHealthManager",
        b"TELECOM_SERVICE" => "android.telecom.TelecomManager",
        b"TELEPHONY_IMS_SERVICE" => "android.telephony.ims.ImsManager",
        b"TELEPHONY_SERVICE" => "android.telephony.TelephonyManager",
        b"TELEPHONY_SUBSCRIPTION_SERVICE" => "android.telephony.SubscriptionManager",
        b"TEXT_CLASSIFICATION_SERVICE" => "android.view.textclassifier.TextClassificationManager",
        b"TEXT_SERVICES_MANAGER_SERVICE" => "android.view.textservice.TextServicesManager",
        b"TV_AD_SERVICE" => "android.media.tv.ad.TvAdManager",
        b"TV_INPUT_SERVICE" => "android.media.tv.TvInputManager",
        b"TV_INTERACTIVE_APP_SERVICE" => "android.media.tv.interactive.TvInteractiveAppManager",
        b"UI_MODE_SERVICE" => "android.app.UiModeManager",
        b"USAGE_STATS_SERVICE" => "android.app.usage.UsageStatsManager",
        b"USB_SERVICE" => "android.hardware.usb.UsbManager",
        b"USER_SERVICE" => "android.os.UserManager",
        b"VIBRATOR_MANAGER_SERVICE" => "android.os.VibratorManager",
        b"VIBRATOR_SERVICE" => "android.os.Vibrator",
        b"VIRTUAL_DEVICE_SERVICE" => "android.companion.virtual.VirtualDeviceManager",
        b"VPN_MANAGEMENT_SERVICE" => "android.net.VpnManager",
        b"WALLPAPER_SERVICE" => "android.app.WallpaperManager",
        b"WIFI_AWARE_SERVICE" => "android.net.wifi.aware.WifiAwareManager",
        b"WIFI_P2P_SERVICE" => "android.net.wifi.p2p.WifiP2pManager",
        b"WIFI_RTT_RANGING_SERVICE" => "android.net.wifi.rtt.WifiRttManager",
        b"WIFI_SERVICE" => "android.net.wifi.WifiManager",
        b"WINDOW_SERVICE" => "android.view.WindowManager",
        _ => return None,
    })
}
