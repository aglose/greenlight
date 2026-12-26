//! lint's `AccessibilityForceFocusDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/AccessibilityForceFocusDetector.kt`.
//! Issues:
//! - AccessibilityFocus: Forcing accessibility focus (kotlin-syntactic)
//!
//! lint visits calls of `performAccessibilityAction(int, Bundle)` that resolve to a method of
//! `android.view.View` (or a subclass), and reports the call, receiver and arguments included,
//! when the first argument evaluates to `ACTION_ACCESSIBILITY_FOCUS` (64) or mentions a name
//! `ACTION_ACCESSIBILITY_FOCUS` anywhere inside (so `if (c) ACTION_ACCESSIBILITY_FOCUS else 0`
//! and `AccessibilityAction.ACTION_ACCESSIBILITY_FOCUS.id` count; the name is matched as written,
//! whatever it resolves to).
//!
//! Ported for Kotlin (greenlight does not parse Java). The receiver must be written with a type that
//! is `android.view.View` or one of the platform's public subclasses of it (from the API 35
//! `android.jar`): a cast, or the declared type of the parameter, property or variable it names.
//! The value: an integer literal `64` (decimal, hex or binary), possibly parenthesized.
//!
//! Not decided (lint reports, greenlight does not): receivers whose type only resolution knows (an
//! implicit `this` in a custom view, a library or project subclass of `View`, a call's return
//! type), and values held in other constants or computed (`1 shl 6`).

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_args, call_start, declared_type, receiver, resolve, type_name};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static ACCESSIBILITY_FOCUS: RuleMeta = RuleMeta {
    id: "AccessibilityFocus",
    origin: Origin::Lint,
    set: "Accessibility",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&ACCESSIBILITY_FOCUS];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"performAccessibilityAction")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        let args = call_args(f, n);
        if args.len() != 2 || !(is_focus_value(f, args[0]) || mentions_focus(f, args[0])) || !is_view(f, recv) {
            return;
        }
        for _ in 0..uast_visits(f, n) {
            out.report(
                &ACCESSIBILITY_FOCUS,
                n,
                call_start(f, n),
                "Do not force accessibility focus, as this interferes with screen readers and gives an inconsistent user experience, especially across apps",
            );
        }
    }
}

/// `evaluate() == ACTION_ACCESSIBILITY_FOCUS` for an `Int` literal.
fn is_focus_value(f: &KtFile, e: u32) -> bool {
    let e = crate::rules::lint::secure_random::skip_parens(f, e);
    if f.tree.k(e) != K::IntConst {
        return false;
    }
    let t: Vec<u8> = f.text(e).iter().copied().filter(|&b| b != b'_').collect();
    let v = if let Some(h) = t.strip_prefix(b"0x").or_else(|| t.strip_prefix(b"0X")) {
        u64::from_str_radix(std::str::from_utf8(h).unwrap_or(""), 16).ok()
    } else if let Some(b) = t.strip_prefix(b"0b").or_else(|| t.strip_prefix(b"0B")) {
        u64::from_str_radix(std::str::from_utf8(b).unwrap_or(""), 2).ok()
    } else {
        std::str::from_utf8(&t).ok().and_then(|s| s.parse::<u64>().ok())
    };
    // A `Long` literal (`64L`) is not equal to the `Int` 64.
    v == Some(64)
}

/// Whether a simple name reference `ACTION_ACCESSIBILITY_FOCUS` is in the expression (not a
/// call's name, not part of a type).
fn mentions_focus(f: &KtFile, e: u32) -> bool {
    f.tree.descendants(e).chain([e]).any(|d| {
        f.tree.k(d) == K::NameRef
            && f.text(d) == b"ACTION_ACCESSIBILITY_FOCUS"
            && f.tree.parent_of(d).is_some_and(|p| match f.tree.k(p) {
                K::Call => f.tree.first_child(p) != Some(d),
                K::UserType | K::ValueArgumentName | K::LabelQualifier => false,
                _ => true,
            })
    })
}

/// Whether the receiver's type is written as `View` or a platform subclass of it.
fn is_view(f: &KtFile, recv: u32) -> bool {
    let mut r = deparenthesize(f, recv);
    while f.tree.k(r) == K::Postfix && f.op_kind(r) == T::ExclExcl {
        match f.tree.first_child(r) {
            Some(c) => r = deparenthesize(f, c),
            None => return false,
        }
    }
    let t = match f.tree.k(r) {
        K::BinaryWithType => f.tree.child(r, K::TypeReference),
        K::NameRef => resolve(f, r).and_then(|d| declared_type(f, d)),
        _ => None,
    };
    let Some((name, simple)) = t.and_then(|t| type_name(f, t)) else { return false };
    // An explicit import (an alias included) says which class a simple name is.
    let (fq, explicit) = match simple.then(|| imported(f, name)).flatten() {
        Some(path) => (path, true),
        None => (name, !simple),
    };
    let last = fq.rsplit(|&b| b == b'.').next().unwrap_or(fq);
    let Ok(i) = VIEWS.binary_search_by(|(s, _)| s.cmp(&last)) else { return false };
    if explicit {
        fq == VIEWS[i].1.as_bytes()
    } else {
        refers_to(f, name, VIEWS[i].1)
    }
}

/// `android.view.View` and its public subclasses in the API 35 platform, by simple name.
static VIEWS: &[(&[u8], &str)] = &[
    (b"AbsListView", "android.widget.AbsListView"),
    (b"AbsSeekBar", "android.widget.AbsSeekBar"),
    (b"AbsSpinner", "android.widget.AbsSpinner"),
    (b"AbsoluteLayout", "android.widget.AbsoluteLayout"),
    (b"ActionMenuView", "android.widget.ActionMenuView"),
    (b"AdapterView", "android.widget.AdapterView"),
    (b"AdapterViewAnimator", "android.widget.AdapterViewAnimator"),
    (b"AdapterViewFlipper", "android.widget.AdapterViewFlipper"),
    (b"AnalogClock", "android.widget.AnalogClock"),
    (b"AppWidgetHostView", "android.appwidget.AppWidgetHostView"),
    (b"AutoCompleteTextView", "android.widget.AutoCompleteTextView"),
    (b"Button", "android.widget.Button"),
    (b"CalendarView", "android.widget.CalendarView"),
    (b"CheckBox", "android.widget.CheckBox"),
    (b"CheckedTextView", "android.widget.CheckedTextView"),
    (b"Chronometer", "android.widget.Chronometer"),
    (b"CompoundButton", "android.widget.CompoundButton"),
    (b"DatePicker", "android.widget.DatePicker"),
    (b"DialerFilter", "android.widget.DialerFilter"),
    (b"DigitalClock", "android.widget.DigitalClock"),
    (b"EditText", "android.widget.EditText"),
    (b"ExpandableListView", "android.widget.ExpandableListView"),
    (b"ExtractEditText", "android.inputmethodservice.ExtractEditText"),
    (b"FragmentBreadCrumbs", "android.app.FragmentBreadCrumbs"),
    (b"FrameLayout", "android.widget.FrameLayout"),
    (b"GLSurfaceView", "android.opengl.GLSurfaceView"),
    (b"Gallery", "android.widget.Gallery"),
    (b"GestureOverlayView", "android.gesture.GestureOverlayView"),
    (b"GridLayout", "android.widget.GridLayout"),
    (b"GridView", "android.widget.GridView"),
    (b"HorizontalScrollView", "android.widget.HorizontalScrollView"),
    (b"ImageButton", "android.widget.ImageButton"),
    (b"ImageSwitcher", "android.widget.ImageSwitcher"),
    (b"ImageView", "android.widget.ImageView"),
    (b"InlineContentView", "android.widget.inline.InlineContentView"),
    (b"KeyboardView", "android.inputmethodservice.KeyboardView"),
    (b"LinearLayout", "android.widget.LinearLayout"),
    (b"ListView", "android.widget.ListView"),
    (b"MediaController", "android.widget.MediaController"),
    (b"MediaRouteButton", "android.app.MediaRouteButton"),
    (b"MultiAutoCompleteTextView", "android.widget.MultiAutoCompleteTextView"),
    (b"NumberPicker", "android.widget.NumberPicker"),
    (b"ProgressBar", "android.widget.ProgressBar"),
    (b"QuickContactBadge", "android.widget.QuickContactBadge"),
    (b"RadioButton", "android.widget.RadioButton"),
    (b"RadioGroup", "android.widget.RadioGroup"),
    (b"RatingBar", "android.widget.RatingBar"),
    (b"RelativeLayout", "android.widget.RelativeLayout"),
    (b"ScrollView", "android.widget.ScrollView"),
    (b"SearchView", "android.widget.SearchView"),
    (b"SeekBar", "android.widget.SeekBar"),
    (b"SlidingDrawer", "android.widget.SlidingDrawer"),
    (b"Space", "android.widget.Space"),
    (b"Spinner", "android.widget.Spinner"),
    (b"SplashScreenView", "android.window.SplashScreenView"),
    (b"StackView", "android.widget.StackView"),
    (b"SurfaceView", "android.view.SurfaceView"),
    (b"Switch", "android.widget.Switch"),
    (b"TabHost", "android.widget.TabHost"),
    (b"TabWidget", "android.widget.TabWidget"),
    (b"TableLayout", "android.widget.TableLayout"),
    (b"TableRow", "android.widget.TableRow"),
    (b"TextClock", "android.widget.TextClock"),
    (b"TextSwitcher", "android.widget.TextSwitcher"),
    (b"TextView", "android.widget.TextView"),
    (b"TextureView", "android.view.TextureView"),
    (b"TimePicker", "android.widget.TimePicker"),
    (b"ToggleButton", "android.widget.ToggleButton"),
    (b"Toolbar", "android.widget.Toolbar"),
    (b"TvInteractiveAppView", "android.media.tv.interactive.TvInteractiveAppView"),
    (b"TvView", "android.media.tv.TvView"),
    (b"TwoLineListItem", "android.widget.TwoLineListItem"),
    (b"VideoView", "android.widget.VideoView"),
    (b"View", "android.view.View"),
    (b"ViewAnimator", "android.widget.ViewAnimator"),
    (b"ViewFlipper", "android.widget.ViewFlipper"),
    (b"ViewGroup", "android.view.ViewGroup"),
    (b"ViewStub", "android.view.ViewStub"),
    (b"ViewSwitcher", "android.widget.ViewSwitcher"),
    (b"WebView", "android.webkit.WebView"),
    (b"ZoomButton", "android.widget.ZoomButton"),
    (b"ZoomControls", "android.widget.ZoomControls"),
];
