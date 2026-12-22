//! lint's `IconDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/IconDetector.java`.
//! Issues:
//! - IconDuplicatesConfig: Identical bitmaps across various configurations
//! - IconDuplicates: Duplicated icons under different names
//! - GifUsage: Using .gif format for bitmaps is discouraged
//! - IconColors: Icon colors do not follow the recommended visual style
//! - IconDensities: Icon densities validation
//! - IconDipSize: Icon density-independent size validation
//! - IconExpectedSize: Icon has incorrect size (off by default)
//! - IconExtension: Icon format does not match the file extension
//! - IconLauncherShape: The launcher icon shape should use a distinct silhouette
//! - IconLocation: Image defined in density-independent drawable folder
//! - IconMissingDensityFolder: Missing density folder
//! - IconMixedNinePatch: Clashing PNG and 9-PNG files
//! - IconNoDpi: Icon appears in both -nodpi and dpi folders
//! - IconXmlAndPng: Icon is specified both as .xml file and as a bitmap
//! - NotificationIconCompatibility: Notification Icon Compatibility (the naming-convention half)
//! - ConvertToWebp: Convert to WebP (off by default)
//! - WebpUnsupported: WebP Unsupported
//!
//! The detector works after each project (`afterCheckEachProject`): for each of the project's
//! `res` directories it lists the folders whose name starts with `drawable` or `mipmap` and the
//! files in them. Here the listing is `p.files` (folders as `FileKind::Dir` entries, empty ones
//! included; every file of a resource folder, dot-files included), grouped by `res` directory;
//! test source sets are left out, as lint's resource folders are the variant's.
//!
//! What the images hold is read with `crate::image`, which answers as Java's `ImageIO` does (the
//! format by content, the size a reader states, the pixels `getRGB` returns) or says it does not
//! know; where it does not, the finding that depends on it is not made. The files are read once,
//! on every core, before the checks run (`Project::read_files`), and only those an enabled issue
//! needs: every bitmap of a `drawable*`/`mipmap*` folder when `IconExtension`, `IconDipSize` or
//! the duplicate checks are on (they are by default), pixels only for the icons `IconColors` and
//! `IconLauncherShape` look at, whole contents compared only among files of the same length.
//!
//! Which icons are launcher, action bar and notification icons: lint goes by the name
//! (`ic_launcher…`, `ic_action_…`/`ic_menu_…`, `ic_stat_…`), by the manifest's `android:icon` and
//! `android:roundIcon` (read here from the module's own manifests), and by code: icons of menus
//! that `onCreateOptionsMenu` inflates are action bar icons, drawables passed to `setSmallIcon` or
//! `new Notification(…)` notification icons. greenlight does not resolve that code, so an icon some
//! menu uses may be an action bar icon, and one whose name Kotlin code mentions (or any, when the
//! project has Java sources) may be a notification icon; where the answer would change what is
//! reported, nothing is.
//!
//! What lint does that looks like a slip, and is reproduced:
//! - Only folders named exactly `drawable-{nodpi,xxxhdpi,xxhdpi,xhdpi,hdpi,mdpi}` count as
//!   density folders (`mipmap-hdpi` and `drawable-hdpi-v21` do not), and the density checks run
//!   only when there is one.
//! - `IconNoDpi` lists, and locates, a name of the `-nodpi` folder in the density folder too
//!   (`new File(folder, name)` for every name of the intersection, which holds both sides).
//! - Locations chained over several files (`chainLocations`) are reported at the last one in
//!   path order.
//! - `IconLocation` skips `.xml` case-sensitively but matches the bitmap extensions ignoring case
//!   (`Lint.endsWith`), as Java's `regionMatches(ignoreCase)` does: `ı` and `İ` match `i`.
//! - `NotificationIconCompatibility` keeps one map per project and makes it anew for each `res`
//!   directory, so only the last directory's icons are reported.
//! - `IconDipSize` compares the height's deviation with the mean height itself (the width's with a
//!   tenth of the mean width), and takes into its sizes the GIF icons `IconColors` decoded.
//! - `IconExpectedSize` expects an `-xxhdpi` icon to be three times the mdpi *width* high.
//! - `IconExtension` lower-cases the extension it names, except for a WebP file named otherwise.
//! - `IconDuplicates`, `IconDuplicatesConfig`: a group whose files all follow the `name_<N>dp.ext`
//!   pattern is allowed.
//! - `IconLauncherShape`: an icon counts as round when its opaque area, compared with the oval
//!   Java2D fills in its bounding box, differs in less than 4% of the pixels. greenlight does not
//!   draw Java2D's oval pixel for pixel: it knows which pixels are surely inside and surely
//!   outside it, and decides only when the uncertain ones cannot change the answer.
//!
//! The densities a Gradle build keeps (`resourceConfigurations`, lint's `getApplicableDensities`)
//! are the only ones asked for; `IconDensities` and `IconMissingDensityFolder` say nothing for a
//! module where they depend on the variant or are not literals (`ModuleInfo::densities`), nor,
//! without a model, where a Groovy script or a plugin of the build sets them (`res_configs_unread`).
//! What greenlight does not know: such a restriction made by a plugin from a repository (without a
//! model; taken to be none) and which source sets lint's variant has (every `res` directory of a
//! module that is not a test source set counts). A Watch Face Format project (no `IconLocation`) is
//! recognised by the module's own manifests and `res/raw*` files; lint reads the merged
//! manifest, which also holds the libraries'. `NotificationIconCompatibility` knows notification
//! icons by their `ic_stat_` name only: lint also takes the drawables passed to `setSmallIcon`
//! in a method that constructs an `android.app.Notification.Builder`, which needs `R` resolved.
//! Of several non-bitmap files of one notification icon, lint reports the last in the order the
//! file system lists the folders (`File.listFiles`, unsorted: on APFS `drawable-v24` came before
//! `drawable-anydpi`); greenlight takes the last by name.
//! `IconMissingDensityFolder` reports at the `res` directory, which project checks can report at
//! only if discovery lists it as a `FileKind::Dir` entry. The checks that depend on the minimum
//! SDK level (`WebpUnsupported`, `ConvertToWebp`) say nothing for a Gradle module whose
//! `minSdk` is not a literal of its build script. `IconDuplicates*` returns without reporting the
//! rest when a configuration (`lint.xml`) ignores one of a group's files; greenlight applies
//! `lint.xml` to the reported file only. `ConvertToWebp` reports at the largest file, the first
//! of equals in a `HashMap`'s order: two largest files of one size are not decided.

use crate::image::{self, Format, Known, Pixels, WebpHeader};
use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};

pub const IMPLEMENTED: bool = true;

pub static ICON_DUPLICATES_CONFIG: RuleMeta = RuleMeta {
    id: "IconDuplicatesConfig",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_DUPLICATES: RuleMeta = RuleMeta {
    id: "IconDuplicates",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static GIF_USAGE: RuleMeta = RuleMeta {
    id: "GifUsage",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_COLORS: RuleMeta = RuleMeta {
    id: "IconColors",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_DENSITIES: RuleMeta = RuleMeta {
    id: "IconDensities",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_DIP_SIZE: RuleMeta = RuleMeta {
    id: "IconDipSize",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_EXPECTED_SIZE: RuleMeta = RuleMeta {
    id: "IconExpectedSize",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_EXTENSION: RuleMeta = RuleMeta {
    id: "IconExtension",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_LAUNCHER_SHAPE: RuleMeta = RuleMeta {
    id: "IconLauncherShape",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_LOCATION: RuleMeta = RuleMeta {
    id: "IconLocation",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_MISSING_DENSITY_FOLDER: RuleMeta = RuleMeta {
    id: "IconMissingDensityFolder",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_MIXED_NINE_PATCH: RuleMeta = RuleMeta {
    id: "IconMixedNinePatch",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_NO_DPI: RuleMeta = RuleMeta {
    id: "IconNoDpi",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ICON_XML_AND_PNG: RuleMeta = RuleMeta {
    id: "IconXmlAndPng",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NOTIFICATION_ICON_COMPATIBILITY: RuleMeta = RuleMeta {
    id: "NotificationIconCompatibility",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static CONVERT_TO_WEBP: RuleMeta = RuleMeta {
    id: "ConvertToWebp",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WEBP_UNSUPPORTED: RuleMeta = RuleMeta {
    id: "WebpUnsupported",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &ICON_DUPLICATES_CONFIG,
    &ICON_DUPLICATES,
    &GIF_USAGE,
    &ICON_COLORS,
    &ICON_DENSITIES,
    &ICON_DIP_SIZE,
    &ICON_EXPECTED_SIZE,
    &ICON_EXTENSION,
    &ICON_LAUNCHER_SHAPE,
    &ICON_LOCATION,
    &ICON_MISSING_DENSITY_FOLDER,
    &ICON_MIXED_NINE_PATCH,
    &ICON_NO_DPI,
    &ICON_XML_AND_PNG,
    &NOTIFICATION_ICON_COMPATIBILITY,
    &CONVERT_TO_WEBP,
    &WEBP_UNSUPPORTED,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A Watch Face Format project: its manifest's `<application>` has the WFF version `<property>`,
/// or a `res/raw*` XML file has a `<WatchFace>` root.
const WFF: u16 = 1;
/// An icon of a manifest's `<application>`, `<activity>` or `<activity-alias>` (`android:icon` or
/// `android:roundIcon`): a launcher icon. `a` is the key (`name` for `@drawable/name`,
/// `@mipmap/name` as written).
const LAUNCHER: u16 = 2;
/// An `android:roundIcon` of any element `visitElement` sees: a round icon. `a` is the key.
const ROUND: u16 = 3;
/// An icon of a menu's `<item>`: an action bar icon if code inflates the menu in
/// `onCreateOptionsMenu`. `a` is the key.
const MENU: u16 = 4;

/// One entry of a `res` directory that the detector lists: a `drawable*` or `mipmap*` folder, or a
/// file in one.
struct Entry<'a> {
    res: &'a str,
    folder: &'a str,
    /// `None` for the folder itself.
    name: Option<&'a str>,
    idx: u32,
}

/// A `drawable*` / `mipmap*` folder: its `FileKind::Dir` entry, and its files.
struct Folder<'a> {
    name: &'a str,
    dir: Option<u32>,
    files: Vec<(&'a str, u32)>,
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest, XmlKind::Menu, XmlKind::Raw, XmlKind::Other]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        if matches!(f.kind, XmlKind::Manifest | XmlKind::Menu) {
            icon_facts(f, out);
        }
        if f.kind == XmlKind::Manifest {
            // `hasWatchFaceFormatVersionProperty`: the first `<application>`'s `<property>`s.
            let Some(app) = subtags(f, root, b"application").next() else { return };
            for prop in subtags(f, app, b"property") {
                if f.attr_uri(prop, ANDROID_URI, b"name").is_some_and(|a| *f.value(a) == *b"com.google.wear.watchface.format.version") {
                    out.fact(WFF, prop, f.elem(prop).start, b"", b"", b"", 0);
                    return;
                }
            }
        } else if f.folder().starts_with("raw") && f.path.ends_with(".xml") && f.name(root) == b"WatchFace" {
            // `hasDeclarativeWatchFaceFile`: the document element's tag name, as written.
            out.fact(WFF, root, f.elem(root).start, b"", b"", b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let check_folders = out.is_enabled(&ICON_DENSITIES)
            || out.is_enabled(&ICON_MISSING_DENSITY_FOLDER)
            || out.is_enabled(&ICON_NO_DPI)
            || out.is_enabled(&ICON_MIXED_NINE_PATCH)
            || out.is_enabled(&ICON_XML_AND_PNG);
        let check_location = out.is_enabled(&ICON_LOCATION);
        let check_gif = out.is_enabled(&GIF_USAGE);
        let check_notifications = out.is_enabled(&NOTIFICATION_ICON_COMPATIBILITY);
        let on = Enabled {
            extension: out.is_enabled(&ICON_EXTENSION),
            colors: out.is_enabled(&ICON_COLORS),
            shape: out.is_enabled(&ICON_LAUNCHER_SHAPE),
            expected: out.is_enabled(&ICON_EXPECTED_SIZE),
            dip: out.is_enabled(&ICON_DIP_SIZE),
            duplicates: out.is_enabled(&ICON_DUPLICATES) || out.is_enabled(&ICON_DUPLICATES_CONFIG),
            webp: out.is_enabled(&CONVERT_TO_WEBP),
            webp_unsupported: out.is_enabled(&WEBP_UNSUPPORTED),
        };
        if !(check_folders || check_location || check_gif || check_notifications || on.any()) {
            return;
        }
        let mut entries: Vec<Entry> = Vec::new();
        for (i, file) in p.files.iter().enumerate() {
            let Some(e) = entry(&file.rel, file.kind == FileKind::Dir, i as u32) else { continue };
            if !p.in_test_sources(e.idx) {
                entries.push(e);
            }
        }
        if entries.is_empty() {
            return;
        }
        entries.sort_by(|a, b| (a.res, a.folder, a.name).cmp(&(b.res, b.folder, b.name)));
        let wff: Vec<u32> = p.own(WFF).iter().map(|f| p.module(f.file)).collect();
        // lint 9.6 reads `ANDROID_LINT_INCLUDE_LDPI` from its environment once; so does this.
        let ldpi = std::env::var("ANDROID_LINT_INCLUDE_LDPI").is_ok_and(|v| v.eq_ignore_ascii_case("true"));

        // The `res` directories, each with its folders, in lint's order per module.
        let mut dirs: Vec<(u32, u32, &str, u32, Vec<Folder>)> = Vec::new();
        let mut i = 0;
        while i < entries.len() {
            let res = entries[i].res;
            let mut folders: Vec<Folder> = Vec::new();
            let mut rank = u32::MAX;
            while i < entries.len() && entries[i].res == res {
                let e = &entries[i];
                rank = rank.min(p.lint_rank(e.idx));
                if folders.last().is_none_or(|f| f.name != e.folder) {
                    folders.push(Folder { name: e.folder, dir: None, files: Vec::new() });
                }
                let folder = folders.last_mut().unwrap();
                match e.name {
                    None => folder.dir = Some(e.idx),
                    Some(name) => folder.files.push((name, e.idx)),
                }
                i += 1;
            }
            let any = entries[i - 1].idx;
            dirs.push((p.module(any), rank, res, any, folders));
        }
        dirs.sort_by_key(|d| (d.0, d.1));

        // What the images hold, read once for every check that needs it.
        let names = Names::new(p);
        let images = if on.any() { read_images(p, &on, &names, &dirs) } else { HashMap::new() };

        // `res_configs_unread`, once a module asks.
        let mut unread: Option<bool> = None;
        let mut d = 0;
        while d < dirs.len() {
            let module = dirs[d].0;
            // `project.getMinSdk()`: the module's build, else the run's level.
            let min_sdk = p.module_info(dirs[d].3).and_then(|m| m.min_sdk).unwrap_or(p.min_sdk);
            // The same, where the images' checks need it known: a Gradle module's literal level,
            // or the run's (stated, or lint's 1 in its command-line layout).
            let min_sdk_known = match p.module_info(dirs[d].3) {
                Some(m) => m.min_sdk.or((p.min_sdk_known).then_some(p.min_sdk)),
                None => Some(p.min_sdk),
            };
            let wff_project = wff.contains(&module);
            // `notificationIconFiles`: made anew for each `res` directory; the last one's is
            // reported.
            let mut notification_icons: Option<Vec<(&str, &str, u32)>> = None;
            while d < dirs.len() && dirs[d].0 == module {
                let (_, _, res, any, folders) = &dirs[d];
                let mut icons = (check_notifications && min_sdk < 21).then(Vec::new);
                let mut density: Vec<(&Folder, Vec<&str>)> = Vec::new();
                let mut other: Vec<(&Folder, Vec<&str>)> = Vec::new();
                let mut sizes = Sizes::default();
                for folder in folders {
                    check_drawable_dir(out, folder, check_location && !wff_project, check_gif, icons.as_mut());
                    if on.any() {
                        check_images(p, out, &on, &names.for_module(p, *any), folder, &images, &mut sizes, min_sdk_known);
                    }
                    if check_folders {
                        let mut names: Vec<&str> = folder.files.iter().map(|f| f.0).filter(|n| is_drawable_file(n)).collect();
                        names.sort_unstable();
                        names.dedup();
                        if is_density_folder(folder.name, ldpi) {
                            density.push((folder, names));
                        } else {
                            other.push((folder, names));
                        }
                    }
                }
                if on.dip {
                    check_dip_sizes(out, &sizes);
                }
                if on.duplicates {
                    check_duplicates(p, out, &sizes);
                }
                if check_folders && !density.is_empty() {
                    let modelled = p.modules.get(module as usize).is_none_or(|m| p.model.as_deref().is_some_and(|model| model.find_module(m).is_some()));
                    let known = modelled || !*unread.get_or_insert_with(|| res_configs_unread(p));
                    let required = required_densities(p.module_info(*any).map(|m| &m.densities), ldpi).filter(|_| known);
                    check_densities(p, out, res, &density, &other, required.as_deref());
                }
                if on.webp {
                    check_convert_to_webp(p, out, &sizes, min_sdk_known);
                }
                if icons.is_some() {
                    notification_icons = icons;
                }
                d += 1;
            }
            for (base, path, idx) in notification_icons.unwrap_or_default() {
                if !is_bitmap_file(path) {
                    out.report_file(
                        &NOTIFICATION_ICON_COMPATIBILITY,
                        idx,
                        format!("Notification icon {base} has to have a raster image to support Android versions below 5.0 (API 21)"),
                    );
                }
            }
        }
    }
}
/// The entry a path of the project is, if it is a `drawable*` / `mipmap*` folder of a `res`
/// directory or a file in one.
fn entry(rel: &str, is_dir: bool, idx: u32) -> Option<Entry<'_>> {
    let (parent, last) = rel.rsplit_once('/')?;
    let (folder_path, name) = if is_dir { (rel, None) } else { (parent, Some(last)) };
    let (res, folder) = folder_path.rsplit_once('/')?;
    if !(res == "res" || res.ends_with("/res")) || !(folder.starts_with("drawable") || folder.starts_with("mipmap")) {
        return None;
    }
    Some(Entry { res, folder, name, idx })
}

/// `checkDrawableDir`, the parts that look at names only.
fn check_drawable_dir<'a>(out: &mut ProjectSink, folder: &Folder<'a>, location: bool, gif: bool, icons: Option<&mut Vec<(&'a str, &'a str, u32)>>) {
    // Watch Face Format projects keep bitmaps in `res/drawable` on purpose.
    if location && folder.name == "drawable" {
        for &(name, idx) in &folder.files {
            // `name.endsWith(DOT_XML)` is case-sensitive; the others are not.
            if name.ends_with(".xml") {
                continue;
            }
            if [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|ext| ends_with_ic(name, ext)) {
                out.report_file(&ICON_LOCATION, idx, format!("Found bitmap drawable `res/drawable/{name}` in densityless folder"));
            }
        }
    }
    if gif {
        for &(name, idx) in &folder.files {
            if ends_with_ic(name, ".gif") {
                out.report_file(&GIF_USAGE, idx, "Using the `.gif` format for bitmaps is discouraged");
            }
        }
    }
    // `checkNotificationIconsCompatibility`: per base name, the first bitmap, else the last file.
    if let Some(icons) = icons {
        for &(name, idx) in &folder.files {
            let base = icon_base_name(name);
            // `isNotificationIcon`: by the naming convention (icons passed to `setSmallIcon` in
            // code are not known here).
            if !base.starts_with("ic_stat_") {
                continue;
            }
            match icons.iter_mut().find(|e| e.0 == base) {
                Some(e) if !is_bitmap_file(e.1) => *e = (base, name, idx),
                Some(_) => {}
                None => icons.push((base, name, idx)),
            }
        }
    }
}

/// `DENSITY_PATTERN`: `^drawable-(nodpi|xxxhdpi|xxhdpi|xhdpi|hdpi|mdpi)$` (and `ldpi` with
/// `ANDROID_LINT_INCLUDE_LDPI=true`).
fn is_density_folder(name: &str, ldpi: bool) -> bool {
    match name.strip_prefix("drawable-") {
        Some(q) => matches!(q, "nodpi" | "xxxhdpi" | "xxhdpi" | "xhdpi" | "hdpi" | "mdpi") || (ldpi && q == "ldpi"),
        None => false,
    }
}

/// `getRequiredDensityFolders`: those of the densities the build keeps, else lint's own list;
/// `None` when greenlight cannot tell which the build keeps.
fn required_densities(kept: Option<&Densities>, ldpi: bool) -> Option<Vec<String>> {
    const WITH_LDPI: [&str; 5] = ["ldpi", "mdpi", "hdpi", "xhdpi", "xxhdpi"];
    let folder = |d: &str| format!("drawable-{d}");
    match kept {
        Some(d) if d.open => None,
        Some(d) if !d.every.is_empty() => Some(d.every.iter().map(|d| folder(d)).collect()),
        _ => Some(WITH_LDPI[usize::from(!ldpi)..].iter().map(|d| folder(d)).collect()),
    }
}

/// Whether `resourceConfigurations` (`resConfigs`) is named where greenlight does not read a build:
/// in a Groovy script (beside a build script, or in a directory of the root: `gradle/android.gradle`),
/// or in the sources of `buildSrc` or an included build. What it does there, and to which module, is
/// not followed.
fn res_configs_unread(p: &Project) -> bool {
    use std::path::{Path, PathBuf};
    // (path, whether it is a directory)
    let listing = |dir: &Path| -> Vec<(PathBuf, bool)> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.path(), e.file_type().is_ok_and(|t| t.is_dir()))).collect()
    };
    let named = |file: &Path, kinds: &[&str]| {
        file.extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.contains(&e))
            && std::fs::read(file).is_ok_and(|text| {
                let text = String::from_utf8_lossy(&text);
                text.contains("resConfig") || text.contains("resourceConfigurations")
            })
    };
    let mut dirs: Vec<PathBuf> = p.modules.iter().map(|m| p.root.join(m)).collect();
    dirs.extend(listing(&p.root).into_iter().filter(|(_, dir)| *dir).map(|(d, _)| d));
    dirs.push(p.root.clone());
    dirs.sort_unstable();
    dirs.dedup();
    if dirs.iter().any(|d| listing(d).iter().any(|(f, _)| named(f, &["gradle"]))) {
        return true;
    }
    // An included build has settings of its own.
    let mut builds = vec![p.root.join("buildSrc")];
    for m in p.modules {
        let above = m.match_indices('/').map(|(i, _)| &m[..i]).chain([m.as_str()]).filter(|d| !d.is_empty()).map(|d| p.root.join(d));
        builds.extend(above.filter(|d| ["settings.gradle.kts", "settings.gradle"].iter().any(|s| d.join(s).is_file())));
    }
    builds.sort_unstable();
    builds.dedup();
    while let Some(dir) = builds.pop() {
        for (path, is_dir) in listing(&dir) {
            if is_dir {
                if !path.file_name().is_some_and(|n| n == "build" || n.to_string_lossy().starts_with('.')) {
                    builds.push(path);
                }
            } else if named(&path, &["kt", "kts", "java", "groovy", "gradle"]) {
                return true;
            }
        }
    }
    false
}

/// `isNoDpiFolder`.
fn is_no_dpi(name: &str) -> bool {
    name.contains("-nodpi")
}

/// `checkDensities`; `required` is `getRequiredDensityFolders`, if known.
fn check_densities(p: &Project, out: &mut ProjectSink, res: &str, density: &[(&Folder, Vec<&str>)], other: &[(&Folder, Vec<&str>)], required: Option<&[String]>) {
    if let Some(required) = required.filter(|_| out.is_enabled(&ICON_MISSING_DENSITY_FOLDER)) {
        let mut missing: Vec<&str> = required.iter().map(String::as_str).filter(|r| !density.iter().any(|(f, _)| f.name == *r)).collect();
        let found_some = missing.len() < required.len();
        if !missing.is_empty() && found_some {
            // `Location.create(res)`: the `res` directory itself.
            if let Some(dir) = find_dir(p, res) {
                sort_java(&mut missing);
                let display = display_path(p, dir, res);
                out.report_dir(&ICON_MISSING_DENSITY_FOLDER, dir, format!("Missing density variation folders in `{display}`: {}", format_list(&missing, 0)));
            }
        }
    }

    if out.is_enabled(&ICON_NO_DPI) {
        let mut no_dpi: Vec<&str> = density.iter().filter(|(f, _)| is_no_dpi(f.name)).flat_map(|(_, n)| n.iter().copied()).collect();
        no_dpi.sort_unstable();
        no_dpi.dedup();
        if !no_dpi.is_empty() {
            let mut in_both: Vec<&str> = Vec::new();
            // `new File(folder, name)`: the folder's path and a name, which may be the `-nodpi`
            // folder's.
            let mut files: Vec<(String, u32)> = Vec::new();
            for (folder, names) in density {
                if is_no_dpi(folder.name) {
                    continue;
                }
                for name in name_intersection(&no_dpi, names) {
                    in_both.push(name);
                    let idx = folder.files.iter().find(|f| f.0 == name).map_or(u32::MAX, |f| f.1);
                    files.push((format!("{res}/{}/{name}", folder.name), idx));
                }
            }
            if !in_both.is_empty() {
                sort_java(&mut in_both);
                in_both.dedup();
                // The last file in path order is where it is reported. A `-nodpi` name that the
                // density folder does not have (`foo.png` against its `foo.jpg`) is a file that
                // does not exist, which greenlight cannot report at.
                files.sort();
                let (_, idx) = files.last().unwrap();
                if *idx != u32::MAX {
                    out.report_file(&ICON_NO_DPI, *idx, format!("The following images appear in both `-nodpi` and in a density folder: {}", format_list(&in_both, 10)));
                }
            }
        }
    }

    if out.is_enabled(&ICON_MIXED_NINE_PATCH) {
        check_mixed_nine_patches(out, res, density);
    }

    if out.is_enabled(&ICON_XML_AND_PNG) {
        check_xml_and_png(p, out, res, density, other);
    }

    if let Some(required) = required.filter(|_| out.is_enabled(&ICON_DENSITIES)) {
        let mut all: Vec<&str> = density.iter().filter(|(f, _)| !is_no_dpi(f.name)).flat_map(|(_, n)| n.iter().copied()).collect();
        all.sort_unstable();
        all.dedup();
        for (folder, names) in density {
            if is_no_dpi(folder.name) || names.len() == all.len() {
                continue;
            }
            let mut delta = name_differences(&all, names);
            if delta.is_empty() {
                continue;
            }
            sort_java(&mut delta);
            let mut found_in = String::new();
            if delta.len() == 1 {
                let mut defined: Vec<&str> = density.iter().filter(|(_, n)| n.contains(&delta[0])).map(|(f, _)| f.name).collect();
                if !defined.is_empty() {
                    sort_java(&mut defined);
                    found_in = format!(" (found in {})", format_list(&defined, 5));
                }
            }
            if !required.iter().any(|r| r == folder.name) {
                continue;
            }
            // `Location.create(file)` for the density folder.
            let Some(dir) = folder.dir else { continue };
            out.report_dir(&ICON_DENSITIES, dir, format!("Missing the following drawables in `{}`: {}{found_in}", folder.name, format_list(&delta, 5)));
        }
    }
}

/// `checkMixedNinePatches`: `foo.png` and `foo.9.png` in one density folder.
fn check_mixed_nine_patches(out: &mut ProjectSink, res: &str, density: &[(&Folder, Vec<&str>)]) {
    let mut conflicts: Vec<&str> = Vec::new();
    for (_, names) in density {
        for name in names {
            let base = icon_base_name(name);
            // A second name with this base, and both `.png` and `.9.png` present.
            if names.iter().filter(|n| icon_base_name(n) == base).count() > 1
                && names.iter().any(|n| n.len() == base.len() + 6 && n.starts_with(base) && n.ends_with(".9.png"))
                && names.iter().any(|n| n.len() == base.len() + 4 && n.starts_with(base) && n.ends_with(".png"))
            {
                conflicts.push(base);
            }
        }
    }
    if conflicts.is_empty() {
        return;
    }
    sort_java(&mut conflicts);
    conflicts.dedup();
    for base in conflicts {
        // Every file of a density folder with that base name; reported at the last by path.
        let mut files: Vec<(String, u32)> = Vec::new();
        for (folder, names) in density {
            for name in names {
                if icon_base_name(name) == base {
                    let idx = folder.files.iter().find(|f| f.0 == *name).map_or(u32::MAX, |f| f.1);
                    files.push((format!("{res}/{}/{name}", folder.name), idx));
                }
            }
        }
        files.sort();
        let (_, idx) = files.last().unwrap();
        out.report_file(&ICON_MIXED_NINE_PATCH, *idx, format!("The files `{base}.png` and `{base}.9.png` clash; both will map to `@drawable/{base}`"));
    }
}

/// The `ICON_XML_AND_PNG` part of `checkDensities`, over the density folders and the others.
fn check_xml_and_png(p: &Project, out: &mut ProjectSink, res: &str, density: &[(&Folder, Vec<&str>)], other: &[(&Folder, Vec<&str>)]) {
    let all = || density.iter().chain(other.iter());
    let mut xml: Vec<&str> = Vec::new();
    let mut bitmaps: Vec<&str> = Vec::new();
    for (folder, names) in all() {
        for &name in names {
            if ends_with_ic(name, ".xml") {
                // `.xml` files in version qualifier folders are left out.
                if !folder.name.contains("-v") {
                    xml.push(name);
                }
            } else if is_drawable_file(name) {
                bitmaps.push(name);
            }
        }
    }
    if xml.is_empty() || bitmaps.is_empty() {
        return;
    }
    xml.sort_unstable();
    xml.dedup();
    bitmaps.sort_unstable();
    bitmaps.dedup();
    let overlap = name_intersection(&xml, &bitmaps);
    let mut bases: Vec<&str> = overlap.iter().map(|n| lint_base_name(n)).collect();
    sort_java(&mut bases);
    bases.dedup();
    for base in bases {
        let mut files: Vec<(String, u32)> = Vec::new();
        for (folder, names) in all() {
            for &name in names {
                if lint_base_name(name) == base {
                    let idx = folder.files.iter().find(|f| f.0 == name).map_or(u32::MAX, |f| f.1);
                    files.push((format!("{res}/{}/{name}", folder.name), idx));
                }
            }
        }
        // `chainLocations` sorts the list in place; the names are then the first `.xml` and the
        // first other file in that order, as project-relative paths.
        files.sort();
        let mut names: Vec<String> = Vec::new();
        let (mut seen_xml, mut seen_other) = (false, false);
        for (path, idx) in &files {
            let is_xml = ends_with_ic(path, ".xml");
            if (is_xml && !seen_xml) || (!is_xml && !seen_other) {
                names.push(display_path(p, *idx, path).to_string());
                if is_xml {
                    seen_xml = true;
                } else {
                    seen_other = true;
                }
            }
        }
        let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
        sort_java(&mut names);
        let (_, idx) = files.last().unwrap();
        out.report_file(&ICON_XML_AND_PNG, *idx, format!("The following images appear both as density independent `.xml` files and as bitmap files: {}", format_list(&names, 10)));
    }
}

/// `nameDifferences(a, b)`: the names of `a` and `b` whose base name is in `a` and not in `b`.
fn name_differences<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    let in_b = |base: &str| b.iter().any(|n| lint_base_name(n) == base);
    // A name of `b` has its base name in `b`: only `a`'s can qualify.
    a.iter().copied().filter(|n| !in_b(lint_base_name(n))).collect()
}

/// `nameIntersection(a, b)`: the names of `a` and `b` whose base name is in both.
fn name_intersection<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    let in_a = |base: &str| a.iter().any(|n| lint_base_name(n) == base);
    let in_b = |base: &str| b.iter().any(|n| lint_base_name(n) == base);
    let mut out: Vec<&str> = a.iter().chain(b.iter()).copied().filter(|n| in_a(lint_base_name(n)) && in_b(lint_base_name(n))).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// `Lint.getBaseName`: up to the first dot, unless that is the first character.
fn lint_base_name(name: &str) -> &str {
    match name.find('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// `IconDetector.getBaseName`: up to the first dot (`.svn` is `""`).
fn icon_base_name(name: &str) -> &str {
    name.find('.').map_or(name, |i| &name[..i])
}

/// `isDrawableFile`: a bitmap or XML extension, ignoring case.
fn is_drawable_file(name: &str) -> bool {
    [".png", ".jpg", ".gif", ".xml", ".jpeg", ".webp"].iter().any(|ext| ends_with_ic(name, ext))
}

/// `SdkUtils.isBitmapFile`, over a path.
fn is_bitmap_file(path: &str) -> bool {
    [".png", ".9.png", ".gif", ".jpeg", ".jpg", ".bmp", ".webp", ".avif"].iter().any(|ext| ends_with_ic(path, ext))
}

/// `String.regionMatches(true, …)` at the end, for an ASCII suffix: Java compares the upper-case
/// forms, then their lower-case forms, so `ı` and `İ` match `i`, `ſ` matches `s` and the Kelvin
/// sign `k`.
fn ends_with_ic(s: &str, suffix: &str) -> bool {
    let mut chars = s.chars().rev();
    for want in suffix.bytes().rev() {
        let Some(c) = chars.next() else { return false };
        let folded = match c {
            'ı' | 'İ' => 'i',
            'ſ' => 's',
            '\u{212A}' => 'k',
            c => c.to_ascii_lowercase(),
        };
        if folded != want.to_ascii_lowercase() as char {
            return false;
        }
    }
    true
}

/// `Lint.formatList(strings, max)`: `", "`-joined, cut after `max` items (lint's driver
/// abbreviates) with `... (N more)`; `max` 0 is no limit. The list is sorted already.
fn format_list(items: &[&str], max: usize) -> String {
    let mut s = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(item);
        if max > 0 && i == max - 1 && items.len() > max {
            s.push_str(&format!("... ({} more)", items.len() - i - 1));
            break;
        }
    }
    s
}

/// Java's `String.compareTo` order (UTF-16 units).
fn sort_java(v: &mut [&str]) {
    v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// The `FileKind::Dir` entry of a directory, if discovery lists it.
fn find_dir(p: &Project, path: &str) -> Option<u32> {
    p.files.iter().position(|f| f.kind == FileKind::Dir && f.rel == path).map(|i| i as u32)
}

/// `Project.getDisplayPath(file)`: the path relative to the lint project's directory (the Gradle
/// module, or the root in lint's command-line layout).
fn display_path<'a>(p: &Project, idx: u32, path: &'a str) -> &'a str {
    let module = if idx == u32::MAX { u32::MAX } else { p.module(idx) };
    match p.modules.get(module as usize) {
        Some(m) if !m.is_empty() => path.strip_prefix(m.as_str()).and_then(|r| r.strip_prefix('/')).unwrap_or(path),
        _ => path,
    }
}

/// `XmlUtils.getFirstSubTagByName` / `getNextTagByName`: the child elements whose DOM local name
/// (the tag after its prefix) is `tag`.
fn subtags<'a>(f: &'a XmlFile, e: u32, tag: &'a [u8]) -> impl Iterator<Item = u32> + 'a {
    f.children(e).filter(move |&c| {
        let n = f.name(c);
        n.iter().rposition(|&b| b == b':').map_or(n, |i| &n[i + 1..]) == tag
    })
}

/// Notes the icons a manifest or menu names (`visitElement` and `addIcon`): `android:icon` and
/// `android:roundIcon` of `<application>`, `<activity>`, `<activity-alias>` (launcher icons) and
/// `<item>` (menu icons), and every `android:roundIcon` of those and of `<service>`, `<provider>`,
/// `<receiver>` (round icons). Tag names as written; the attributes by namespace.
fn icon_facts(f: &XmlFile, out: &mut Sink) {
    for e in f.elems() {
        let tag = f.name(e);
        let launcher = matches!(tag, b"application" | b"activity" | b"activity-alias");
        let menu = tag == b"item";
        if !(launcher || menu || matches!(tag, b"service" | b"provider" | b"receiver")) {
            continue;
        }
        for (attr, round) in [(&b"icon"[..], false), (&b"roundIcon"[..], true)] {
            let Some(a) = f.attr_uri(e, ANDROID_URI, attr) else { continue };
            let value = f.value(a);
            // `@drawable/x` is keyed `x`; `@mipmap/x` as written; anything else is no icon.
            let key: &[u8] = if let Some(name) = value.strip_prefix(b"@drawable/") {
                name
            } else if value.starts_with(b"@mipmap/") {
                &value
            } else {
                continue;
            };
            if launcher {
                out.fact(LAUNCHER, e, f.elem(e).start, key, b"", b"", 0);
            } else if menu {
                out.fact(MENU, e, f.elem(e).start, key, b"", b"", 0);
            }
            if round {
                out.fact(ROUND, e, f.elem(e).start, key, b"", b"", 0);
            }
        }
    }
}

/// Which of the issues that read images are on.
struct Enabled {
    extension: bool,
    colors: bool,
    shape: bool,
    expected: bool,
    dip: bool,
    duplicates: bool,
    webp: bool,
    webp_unsupported: bool,
}

impl Enabled {
    fn any(&self) -> bool {
        self.extension || self.colors || self.shape || self.expected || self.dip || self.duplicates || self.webp || self.webp_unsupported
    }

    /// `pixelSizes` and `fileSizes` are collected.
    fn sizes(&self) -> bool {
        self.dip || self.duplicates || self.webp
    }
}

/// The icons manifests and menus name, per module (lint analyses a module at a time; launcher
/// and round icons are its own manifests'), and the menus' icons of the whole project (any of
/// them may be inflated by code greenlight does not resolve).
struct Names {
    launcher: HashMap<u32, HashSet<Vec<u8>>>,
    round: HashMap<u32, HashSet<Vec<u8>>>,
    menu: HashSet<Vec<u8>>,
    java: bool,
}

/// `Names` as one module sees them.
struct ModuleNames<'a> {
    p: &'a Project<'a>,
    launcher: Option<&'a HashSet<Vec<u8>>>,
    round: Option<&'a HashSet<Vec<u8>>>,
    menu: &'a HashSet<Vec<u8>>,
    java: bool,
}

/// What `IconColors` checks an icon for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorKind {
    /// Grey only.
    ActionBar,
    /// White only.
    Notification,
}

impl Names {
    fn new(p: &Project) -> Names {
        let mut n = Names { launcher: HashMap::new(), round: HashMap::new(), menu: HashSet::new(), java: p.has_java() };
        for fact in p.own(LAUNCHER) {
            if !p.in_test_sources(fact.file) {
                n.launcher.entry(p.module(fact.file)).or_default().insert(p.s(fact.a).to_vec());
            }
        }
        for fact in p.own(ROUND) {
            if !p.in_test_sources(fact.file) {
                n.round.entry(p.module(fact.file)).or_default().insert(p.s(fact.a).to_vec());
            }
        }
        for fact in p.own(MENU) {
            n.menu.insert(p.s(fact.a).to_vec());
        }
        n
    }

    fn for_module<'a>(&'a self, p: &'a Project<'a>, file: u32) -> ModuleNames<'a> {
        let m = p.module(file);
        ModuleNames { p, launcher: self.launcher.get(&m), round: self.round.get(&m), menu: &self.menu, java: self.java }
    }
}

impl ModuleNames<'_> {
    /// The key lint's sets use: `@mipmap/name` in a `mipmap*` folder, else the name.
    fn key(folder: &str, base: &str) -> Vec<u8> {
        if folder.starts_with("mipmap") {
            format!("@mipmap/{base}").into_bytes()
        } else {
            base.as_bytes().to_vec()
        }
    }

    /// `isLauncherIcon`.
    fn is_launcher(&self, folder: &str, base: &str) -> bool {
        (base.starts_with("ic_launcher") && !is_adaptive_icon_layer(base)) || self.launcher.is_some_and(|s| s.contains(&Self::key(folder, base)))
    }

    /// `isRoundIcon`.
    fn is_round(&self, folder: &str, base: &str) -> bool {
        base.ends_with("_round") || self.round.is_some_and(|s| s.contains(&Self::key(folder, base)))
    }

    /// May code make this an action bar icon (a menu with it inflated in `onCreateOptionsMenu`)?
    fn maybe_menu_icon(&self, folder: &str, base: &str) -> bool {
        self.menu.contains(&Self::key(folder, base))
    }

    /// May code make this a notification icon (`setSmallIcon(R.drawable.x)`, `new Notification(…)`)?
    fn maybe_code_notification(&self, base: &str) -> bool {
        self.java || self.p.mentioned(base.as_bytes())
    }

    /// What `IconColors` checks an icon for (`isActionBarIcon(context, …)`, `isNotificationIcon`),
    /// if it is decided.
    fn color_kind(&self, folder: &str, base: &str) -> Known<Option<ColorKind>> {
        if base.starts_with("ic_action_") || base.starts_with("ic_menu_") {
            return Known::Is(Some(ColorKind::ActionBar));
        }
        if self.maybe_menu_icon(folder, base) {
            return Known::Unknown;
        }
        if base.starts_with("ic_stat_") {
            return Known::Is(Some(ColorKind::Notification));
        }
        if self.maybe_code_notification(base) {
            return Known::Unknown;
        }
        Known::Is(None)
    }

    /// The mdpi size `checkExpectedSizes` expects of an icon, if any, when that is decided
    /// whatever code makes of it.
    fn expected_mdpi(&self, folder: &str, base: &str, name: &str) -> Known<Option<u32>> {
        let launcher = self.is_launcher(folder, base);
        let action_by_name = base.starts_with("ic_action_");
        let maybe_action = self.maybe_menu_icon(folder, base);
        let notification_by_name = base.starts_with("ic_stat_");
        let maybe_notification = self.maybe_code_notification(base);
        let pick = |action: bool, notification: bool| -> Option<u32> {
            if launcher {
                Some(48)
            } else if action || name.starts_with("ic_dialog_") || name.starts_with("ic_tab_") {
                Some(32)
            } else if notification {
                Some(24)
            } else if is_adaptive_icon_layer(base) {
                Some(108)
            } else if name.starts_with("ic_menu_") {
                Some(32)
            } else {
                None
            }
        };
        let first = pick(action_by_name, notification_by_name);
        for (a, n) in [(action_by_name || maybe_action, notification_by_name), (action_by_name, notification_by_name || maybe_notification), (action_by_name || maybe_action, notification_by_name || maybe_notification)] {
            if pick(a, n) != first {
                return Known::Unknown;
            }
        }
        Known::Is(first)
    }
}

/// `isAdaptiveIconLayer`.
fn is_adaptive_icon_layer(base: &str) -> bool {
    base.starts_with("ic_launcher") && (base.ends_with("_foreground") || base.ends_with("_background"))
}

/// What the checks learn from one file.
struct Info {
    len: u64,
    /// The first reader by content.
    reader: Known<Option<Format>>,
    /// `getSize(file)`.
    size: Known<Option<(u32, u32)>>,
    webp: Option<WebpHeader>,
    /// `ImageIO.read`, summarised, when a check asked for the pixels.
    image: Option<Known<Option<Pixelwise>>>,
}

/// What the checks ask of a decoded image.
struct Pixelwise {
    width: u32,
    height: u32,
    /// Some pixel has alpha 0.
    any_transparent: bool,
    /// Some pixel that is not fully transparent is not grey (`IconColors` for action bar icons);
    /// `None` when the colours are not known.
    not_grey: Option<bool>,
    /// `isWhite`; `None` when the colours are not known.
    white: Option<bool>,
    /// `isRound`, when asked.
    round: Known<bool>,
}

/// Reads the files the enabled checks need, on every core: each bitmap of the folders for its
/// format and size, and the pixels of the icons `IconColors` and `IconLauncherShape` check.
fn read_images(p: &Project, on: &Enabled, names: &Names, dirs: &[(u32, u32, &str, u32, Vec<Folder>)]) -> HashMap<u32, Info> {
    // Per file: (decode the pixels, decide roundness).
    let mut want: Vec<(u32, bool, bool)> = Vec::new();
    for (_, _, _, any, folders) in dirs {
        let n = names.for_module(p, *any);
        for folder in folders {
            for &(name, idx) in &folder.files {
                let base = icon_base_name(name);
                let drawable = is_drawable_file(name) && !ends_with_ic(name, ".xml");
                let nine = ends_with_ic(name, ".9.png");
                let sized = [".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| ends_with_ic(name, e));
                let header = (on.extension && drawable) || ((on.sizes() || on.expected) && sized && !nine) || (on.webp_unsupported && ends_with_ic(name, ".webp"));
                let colors = on.colors && drawable && !nine && matches!(n.color_kind(folder.name, base), Known::Is(Some(_)));
                let launcher = on.shape && n.is_launcher(folder.name, base) && !ends_with_ic(name, ".xml") && !nine;
                if header || colors || launcher {
                    want.push((idx, colors || launcher, launcher && n.is_round(folder.name, base)));
                }
            }
        }
    }
    let files: Vec<u32> = want.iter().map(|w| w.0).collect();
    let asks: HashMap<u32, (bool, bool)> = want.iter().map(|w| (w.0, (w.1, w.2))).collect();
    let infos = p.read_files(&files, |file, bytes| {
        let (decode, round) = asks[&file];
        bytes.map(|b| analyse(b, ends_with_ic(p.path(file), ".webp"), decode, round))
    });
    let mut map = HashMap::new();
    for (file, info) in files.into_iter().zip(infos) {
        if let Some(info) = info {
            map.insert(file, info);
        }
    }
    map
}

/// What one file holds, as the checks ask it.
fn analyse(b: &[u8], path_is_webp: bool, decode: bool, round: bool) -> Info {
    let reader = image::reader(b);
    let size = image::lint_size(b, path_is_webp);
    let webp = image::webp_header(b);
    let image = decode.then(|| match image::read(b) {
        Known::Unknown => Known::Unknown,
        Known::Is(None) => Known::Is(None),
        Known::Is(Some(img)) => {
            let any_transparent = match &img.pixels {
                Pixels::Argb(px) => px.iter().any(|&c| c >> 24 == 0),
                Pixels::Opaque => false,
            };
            let not_grey = match &img.pixels {
                Pixels::Argb(px) => Some(px.iter().any(|&c| c >> 24 != 0 && !((c >> 16) & 0xff == (c >> 8) & 0xff && (c >> 16) & 0xff == c & 0xff))),
                Pixels::Opaque => None,
            };
            let white = matches!(img.pixels, Pixels::Argb(_)).then(|| is_white(&img));
            let round = if round { is_round(&img) } else { Known::Unknown };
            Known::Is(Some(Pixelwise { width: img.width, height: img.height, any_transparent, not_grey, white, round }))
        }
    });
    Info { len: b.len() as u64, reader, size, webp, image }
}

/// `IconDetector.isWhite`: every pixel that is not fully transparent is white, or a grey that
/// differs from one of its neighbours (anti-aliasing).
fn is_white(img: &image::Image) -> bool {
    let (w, h) = (img.width, img.height);
    let rgb = |x: u32, y: u32| img.rgb(x, y).unwrap_or(0);
    for y in 0..h {
        for x in 0..w {
            let c = rgb(x, y);
            if c & 0xFF00_0000 != 0 && c & 0xFF_FFFF != 0xFF_FFFF {
                let (r, g, b) = ((c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff);
                if r == g && r == b {
                    if (x < w - 1 && c != rgb(x + 1, y)) || (x > 0 && c != rgb(x - 1, y)) || (y < h - 1 && c != rgb(x, y + 1)) || (y > 0 && c != rgb(x, y - 1)) {
                        continue;
                    }
                }
                return false;
            }
        }
    }
    true
}

/// `IconDetector.isRound`: the opaque area's bounding box must be about square, and the area must
/// differ from the oval `Graphics.fillOval` draws in that box in less than 4% of the pixels
/// (pixels of alpha 1 to 63 not counted). Java2D's oval is not drawn here pixel for pixel: a
/// pixel whose centre is well inside or outside the ideal ellipse (by 1.5 pixels, 3 for a small
/// or flat one; measured on 1,500 of Java2D's ovals the most it strays is 1.2 and 2.55) is
/// decided, the rest may go either way, and the answer is `Unknown` when they could change it.
fn is_round(img: &image::Image) -> Known<bool> {
    let (w, h) = (img.width as i64, img.height as i64);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX as i64, i32::MAX as i64, 0i64, 0i64);
    for y in 0..h {
        for x in 0..w {
            if img.alpha(x as u32, y as u32) != 0 {
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                min_x = min_x.min(x);
                min_y = min_y.min(y);
            }
        }
    }
    // Java's `int` arithmetic: with no opaque pixel the shape is `0 - MAX_VALUE + 1` wide.
    let shape_w = (max_x - min_x + 1) as i32;
    let shape_h = (max_y - min_y + 1) as i32;
    if (shape_w.wrapping_sub(shape_h)).wrapping_abs() > (w / 10) as i32 {
        return Known::Is(false);
    }
    let (cx, cy, rx, ry) = (min_x as f64 + shape_w as f64 / 2.0, min_y as f64 + shape_h as f64 / 2.0, shape_w as f64 / 2.0, shape_h as f64 / 2.0);
    let margin = if shape_w.min(shape_h) >= 8 && 2 * shape_w.min(shape_h) >= shape_w.max(shape_h) { 1.5 } else { 3.0 };
    let inside = |px: f64, py: f64, ax: f64, ay: f64| ax > 0.0 && ay > 0.0 && ((px - cx) / ax).powi(2) + ((py - cy) / ay).powi(2) <= 1.0;
    const THRESHOLD: u32 = 64;
    let (mut sure, mut unsure) = (0u64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let a = img.alpha(x as u32, y as u32);
            if a > 0 && a < THRESHOLD {
                continue;
            }
            let original = a < THRESHOLD;
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            // A negative width or height draws nothing.
            let circle = if shape_w <= 0 || shape_h <= 0 {
                Some(false)
            } else if inside(px, py, rx - margin, ry - margin) {
                Some(true)
            } else if !inside(px, py, rx + margin, ry + margin) {
                Some(false)
            } else {
                None
            };
            match circle {
                // `cir` is "the circle's alpha is below the threshold".
                // Drawn (`c`), the circle's alpha is 255: it differs where the source is
                // transparent.
                Some(c) if original == c => sure += 1,
                Some(_) => {}
                None => unsure += 1,
            }
        }
    }
    let total = (w * h) as f64;
    let least = 100.0 * sure as f64 / total;
    let most = 100.0 * (sure + unsure) as f64 / total;
    if most < 4.0 {
        Known::Is(true)
    } else if least >= 4.0 {
        Known::Is(false)
    } else {
        Known::Unknown
    }
}

/// `pixelSizes` and `fileSizes` of one `res` directory: per file, its folder, name and what is
/// known of it.
#[derive(Default)]
struct Sizes<'a> {
    /// `pixelSizes`: `None` inside is lint's null (no size).
    pixel: Vec<(u32, &'a str, &'a str, Known<Option<(u32, u32)>>)>,
    /// `fileSizes`.
    file: Vec<(u32, &'a str, &'a str, u64)>,
}

/// The parts of `checkDrawableDir` that read images.
#[allow(clippy::too_many_arguments)]
fn check_images<'a>(p: &Project, out: &mut ProjectSink, on: &Enabled, names: &ModuleNames, folder: &Folder<'a>, images: &HashMap<u32, Info>, sizes: &mut Sizes<'a>, min_sdk: Option<u32>) {
    let info = |idx: u32| images.get(&idx);
    if on.extension {
        for &(name, idx) in &folder.files {
            if is_drawable_file(name) && !ends_with_ic(name, ".xml") {
                if let Some(i) = info(idx) {
                    check_extension(out, name, idx, i);
                }
            }
        }
    }
    // `checkColor`, and the sizes it leaves in `pixelSizes`.
    let mut decoded: HashMap<u32, Known<Option<(u32, u32)>>> = HashMap::new();
    if on.colors {
        for &(name, idx) in &folder.files {
            if !(is_drawable_file(name) && !ends_with_ic(name, ".xml") && !ends_with_ic(name, ".9.png")) {
                continue;
            }
            let kind = names.color_kind(folder.name, icon_base_name(name));
            let image = match (&kind, info(idx).and_then(|i| i.image.as_ref())) {
                (Known::Is(None), _) => continue,
                (Known::Is(Some(_)), Some(image)) => image,
                _ => {
                    decoded.insert(idx, Known::Unknown);
                    continue;
                }
            };
            match image {
                Known::Is(Some(img)) => {
                    decoded.insert(idx, Known::Is(Some((img.width, img.height))));
                    let bad = match kind {
                        Known::Is(Some(ColorKind::ActionBar)) => img.not_grey,
                        _ => img.white.map(|w| !w),
                    };
                    if bad == Some(true) {
                        let msg = if kind == Known::Is(Some(ColorKind::ActionBar)) {
                            "Action Bar icons should use a single gray color (`#333333` for light themes (with 60%/30% opacity for enabled/disabled), and `#FFFFFF` with opacity 80%/30% for dark themes"
                        } else {
                            "Notification icons must be entirely white"
                        };
                        out.report_file(&ICON_COLORS, idx, msg);
                    }
                }
                Known::Is(None) => {}
                Known::Unknown => {
                    decoded.insert(idx, Known::Unknown);
                }
            }
        }
    }
    if on.shape {
        for &(name, idx) in &folder.files {
            let base = icon_base_name(name);
            if !names.is_launcher(folder.name, base) || ends_with_ic(name, ".xml") || ends_with_ic(name, ".9.png") {
                continue;
            }
            let Some(Known::Is(Some(img))) = info(idx).and_then(|i| i.image.as_ref()) else { continue };
            if names.is_round(folder.name, base) {
                match img.round {
                    Known::Is(true) => {}
                    Known::Is(false) => {
                        out.report_file(&ICON_LAUNCHER_SHAPE, idx, "Launcher icon used as round icon did not have a circular shape");
                        continue;
                    }
                    Known::Unknown => continue,
                }
            }
            if !img.any_transparent {
                out.report_file(&ICON_LAUNCHER_SHAPE, idx, "Launcher icons should not fill every pixel of their square region; see the design guide for details");
            }
        }
    }
    if on.expected {
        check_expected_sizes(out, names, folder, images);
    }
    if on.sizes() {
        for &(name, idx) in &folder.files {
            if ends_with_ic(name, ".gif") || !is_drawable_file(name) {
                // A GIF's size is in `pixelSizes` only when `checkColor` read it.
                if let Some(size) = decoded.get(&idx) {
                    if *size != Known::Is(None) {
                        sizes.pixel.push((idx, folder.name, name, size.clone()));
                    }
                }
                continue;
            }
            if ![".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| ends_with_ic(name, e)) {
                continue;
            }
            if !ends_with_ic(name, ".9.png") {
                let size = match decoded.get(&idx) {
                    // `checkColor`'s image has the size the reader states.
                    Some(Known::Is(Some(s))) => Known::Is(Some(*s)),
                    _ => info(idx).map_or(Known::Unknown, |i| i.size.clone()),
                };
                sizes.pixel.push((idx, folder.name, name, size));
            }
            let len = match info(idx) {
                Some(i) => Some(i.len),
                None => p.file_len(idx),
            };
            if let Some(len) = len {
                sizes.file.push((idx, folder.name, name, len));
            }
        }
    }
    if on.webp_unsupported && !folder.files.is_empty() {
        check_webp_supported(out, folder, images, min_sdk);
    }
}

/// `checkExtension`: the format the first `ImageIO` reader names, against the extension.
fn check_extension(out: &mut ProjectSink, name: &str, idx: u32, info: &Info) {
    match &info.reader {
        Known::Unknown => {}
        Known::Is(None) => {
            // No reader: a WebP file under another name is named as one.
            if !ends_with_ic(name, ".webp") && info.webp.is_some() {
                let ext = &name[name.rfind('.').map_or(0, |i| i + 1)..];
                out.report_file(&ICON_EXTENSION, idx, format!("Misleading file extension; named `.{ext}` but the file format is `webp`"));
            }
        }
        Known::Is(Some(format)) => {
            let ext = name[name.rfind('.').map_or(0, |i| i + 1)..].to_lowercase();
            if !format.name().eq_ignore_ascii_case(&ext) {
                if ends_with_ic(name, ".jpg") && *format == Format::Jpeg {
                    return;
                }
                out.report_file(&ICON_EXTENSION, idx, format!("Misleading file extension; named `.{ext}` but the file format is `{}`", format.name()));
            }
        }
    }
}

/// `checkExpectedSizes` and `checkSize`.
fn check_expected_sizes(out: &mut ProjectSink, names: &ModuleNames, folder: &Folder, images: &HashMap<u32, Info>) {
    for &(name, idx) in &folder.files {
        let base = icon_base_name(name);
        let Known::Is(Some(mdpi)) = names.expected_mdpi(folder.name, base, name) else { continue };
        if !((ends_with_ic(name, ".png") && !ends_with_ic(name, ".9.png")) || ends_with_ic(name, ".webp") || ends_with_ic(name, ".jpg") || ends_with_ic(name, ".jpeg")) {
            continue;
        }
        let f = folder.name;
        let (width, height) = if f.starts_with("drawable-mdpi") {
            (mdpi, mdpi)
        } else if f.starts_with("drawable-hdpi") {
            let v = (mdpi as f32 * 3.0 / 2.0).round() as u32;
            (v, v)
        } else if f.starts_with("drawable-xhdpi") {
            (mdpi * 2, mdpi * 2)
        } else if f.starts_with("drawable-xxhdpi") {
            (mdpi * 3, mdpi * 3)
        } else if f.starts_with("drawable-ldpi") {
            let v = (mdpi as f32 * 3.0 / 4.0).round() as u32;
            (v, v)
        } else {
            match folder_density(f) {
                Known::Is(Some(dpi)) => (mdpi * dpi / 160, mdpi * dpi / 160),
                _ => continue,
            }
        };
        let Some(Known::Is(Some((w, h)))) = images.get(&idx).map(|i| &i.size) else { continue };
        if (*w, *h) != (width, height) {
            out.report_file(&ICON_EXPECTED_SIZE, idx, format!("Incorrect icon size for `{f}/{name}`: expected {width}x{height}, but was {w}x{h}"));
        }
    }
}

/// The density `FolderConfiguration.getConfigForFolder(name)` finds in a folder name, for names
/// greenlight parses as it does: a type, then a density, then perhaps a version. `Is(None)` when
/// there is no density qualifier or it is `nodpi` or `anydpi` (`hasFakeValue`); `Unknown` for
/// other combinations of qualifiers.
fn folder_density(folder: &str) -> Known<Option<u32>> {
    let mut parts = folder.split('-');
    parts.next();
    let quals: Vec<&str> = parts.collect();
    let dpi = |q: &str| -> Option<Option<u32>> {
        Some(match q {
            "ldpi" => Some(120),
            "mdpi" => Some(160),
            "tvdpi" => Some(213),
            "hdpi" => Some(240),
            "xhdpi" => Some(320),
            "xxhdpi" => Some(480),
            "xxxhdpi" => Some(640),
            // `Density.NODPI` (0xFFFF) and `ANYDPI` (0xFFFE) are not fake values to `checkSize`.
            "nodpi" => Some(65535),
            "anydpi" => Some(65534),
            _ => {
                let n = q.strip_suffix("dpi")?;
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || n.len() > 5 {
                    return None;
                }
                Some(n.parse().ok()?)
            }
        })
    };
    let version = |q: &str| q.strip_prefix('v').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    match quals.as_slice() {
        [] => Known::Is(None),
        [d] if dpi(d).is_some() => Known::Is(dpi(d).unwrap()),
        [d, v] if dpi(d).is_some() && version(v) => Known::Is(dpi(d).unwrap()),
        _ if quals.iter().all(|q| dpi(q).is_none() && !q.ends_with("dpi")) => Known::Is(None),
        _ => Known::Unknown,
    }
}

/// `checkWebpSupported`, for one folder.
fn check_webp_supported(out: &mut ProjectSink, folder: &Folder, images: &HashMap<u32, Info>, min_sdk: Option<u32>) {
    let Some(project_min) = min_sdk else { return };
    // `getResourceFolderVersion`: a `v<N>` qualifier.
    let folder_version = folder.name.split('-').find_map(|q| q.strip_prefix('v').filter(|n| !n.is_empty() && n.len() < 10 && n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse::<i64>().ok())).unwrap_or(-1);
    let min = (project_min as i64).max(folder_version);
    if min >= 18 {
        return;
    }
    for &(name, idx) in &folder.files {
        if !ends_with_ic(name, ".webp") {
            continue;
        }
        if is_adaptive_icon_layer(icon_base_name(name)) {
            // `minSdkLessThan(18)`, of the project.
            if project_min < 18 {
                out.report_file(&WEBP_UNSUPPORTED, idx, "Adaptive icon bitmaps must be in PNG format");
            }
            continue;
        }
        let Some(header) = images.get(&idx).and_then(|i| i.webp) else { continue };
        let simple = header.format == "VP8";
        let required = if simple { 15 } else { 18 };
        // `filterIncident`: only below 18 for the project, with the folder's level.
        if required > min && project_min < 18 {
            let msg = if simple { "WebP requires Android 4.0 (API 15)" } else { "WebP extended or lossless format requires Android 4.2.1 (API 18)" };
            out.report_file(&WEBP_UNSUPPORTED, idx, format!("{msg}; current minSdkVersion is {min}"));
        }
    }
}

/// `DENSITY_QUALIFIERS`, in lint's order.
const DENSITY_QUALIFIERS: [&str; 6] = ["-ldpi", "-mdpi", "-hdpi", "-xhdpi", "-xxhdpi", "-xxxhdpi"];

/// `getMdpiScalingFactor`.
fn mdpi_scaling_factor(folder: &str) -> f32 {
    if folder.contains("-mdpi") {
        1.0
    } else if folder.contains("-hdpi") {
        1.5
    } else if folder.contains("-xhdpi") {
        2.0
    } else if folder.contains("-xxhdpi") {
        3.0
    } else if folder.contains("-xxxhdpi") {
        4.0
    } else if folder.contains("-ldpi") {
        0.75
    } else {
        0.0
    }
}

/// `DP_NAME_PATTERN`, `.+_(\d+)dp\.[a-zA-Z]+`: the digits, when the name matches.
fn dp_name(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    if ext.is_empty() || !ext.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let stem = stem.strip_suffix("dp")?;
    let digits = stem.len() - stem.bytes().rev().take_while(|b| b.is_ascii_digit()).count();
    let (before, num) = stem.split_at(digits);
    if num.is_empty() {
        return None;
    }
    let before = before.strip_suffix('_')?;
    (!before.is_empty()).then_some(num)
}

/// `checkDipSizes`: per name, per configuration once the density is taken out, the sizes in dp
/// must agree.
fn check_dip_sizes(out: &mut ProjectSink, sizes: &Sizes) {
    // name -> configuration -> files
    let mut config: HashMap<&str, Vec<(String, Vec<&(u32, &str, &str, Known<Option<(u32, u32)>>)>)>> = HashMap::new();
    for e in &sizes.pixel {
        let (_, folder, name, _) = e;
        let Some((at, q)) = DENSITY_QUALIFIERS.iter().find_map(|q| folder.find(q).map(|at| (at, q))) else { continue };
        let parent = format!("{}{}", &folder[..at], &folder[at + q.len()..]);
        let groups = config.entry(name).or_default();
        match groups.iter_mut().find(|g| g.0 == parent) {
            Some(g) => g.1.push(e),
            None => groups.push((parent, vec![e])),
        }
    }
    for groups in config.values() {
        for (_, files) in groups {
            let mut dips: Vec<(u32, String, (i64, i64), (u32, u32))> = Vec::new();
            let mut unknown = false;
            for &&(idx, folder, name, ref size) in files {
                let factor = mdpi_scaling_factor(folder);
                if factor <= 0.0 {
                    continue;
                }
                let (w, h) = match size {
                    Known::Is(Some(s)) => *s,
                    Known::Is(None) => continue,
                    Known::Unknown => {
                        unknown = true;
                        continue;
                    }
                };
                let dip = ((w as f32 / factor).round() as i64, (h as f32 / factor).round() as i64);
                dips.push((idx, format!("{folder}/{name}"), dip, (w, h)));
                if let Some(dp) = dp_name(name) {
                    let Ok(n) = dp.parse::<i32>() else { continue };
                    let n = n as i64;
                    if (dip.0 - n).abs() > 2 || (dip.1 - n).abs() > 2 {
                        out.report_file(
                            &ICON_DIP_SIZE,
                            idx,
                            format!(
                                "Suspicious file name `{name}`: The implied {dp} `dp` size does not match the actual `dp` size (pixel size {w}\u{d7}{h} in a `{folder}` folder computes to {}\u{d7}{} `dp`)",
                                dip.0, dip.1
                            ),
                        );
                    }
                }
            }
            if unknown || dips.is_empty() {
                continue;
            }
            let count = dips.len() as i64;
            let mean_w = dips.iter().map(|d| d.2 .0).sum::<i64>() / count;
            let mean_h = dips.iter().map(|d| d.2 .1).sum::<i64>() / count;
            let sq_w: i64 = dips.iter().map(|d| (d.2 .0 - mean_w).pow(2)).sum();
            let sq_h: i64 = dips.iter().map(|d| (d.2 .1 - mean_h).pow(2)).sum();
            let dev_w = (sq_w as f64 / count as f64).sqrt();
            let dev_h = (sq_h as f64 / count as f64).sqrt();
            if dev_w > (mean_w / 10) as f64 || dev_h > mean_h as f64 {
                // By decreasing dp size, then path: the last is where it is reported.
                dips.sort_by(|a, b| b.2 .0.cmp(&a.2 .0).then(b.2 .1.cmp(&a.2 .1)).then_with(|| a.1.encode_utf16().cmp(b.1.encode_utf16())));
                let mut examples: Vec<String> = dips.iter().map(|d| format!("{}: {}x{} dp ({}x{} px)", d.1, d.2 .0, d.2 .1, d.3 .0, d.3 .1)).collect();
                examples.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                let name = files[0].2;
                let at = dips.last().unwrap().0;
                out.report_file(&ICON_DIP_SIZE, at, format!("The image `{name}` varies significantly in its density-independent (dip) size across the various density versions: {}", examples.join(", ")));
            }
        }
    }
}

/// `checkDuplicates`: files of one length, split by pixel size, compared byte for byte.
fn check_duplicates(p: &Project, out: &mut ProjectSink, sizes: &Sizes) {
    let mut by_len: HashMap<u64, Vec<&(u32, &str, &str, u64)>> = HashMap::new();
    for e in &sizes.file {
        by_len.entry(e.3).or_default().push(e);
    }
    let dims: HashMap<u32, &Known<Option<(u32, u32)>>> = sizes.pixel.iter().map(|e| (e.0, &e.3)).collect();
    // What lint reports, held back: it returns from `checkDuplicates` at the first group one of
    // whose files the configuration ignores, in an order (`HashMap`s of sizes) greenlight does not
    // follow, so then nothing of this `res` directory is reported.
    let mut reports: Vec<(&'static RuleMeta, u32, String)> = Vec::new();
    let mut ignored = false;
    for candidates in by_len.values() {
        if candidates.len() < 2 {
            continue;
        }
        // Split by pixel size; files without one join every part.
        let mut parts: Vec<((u32, u32), Vec<&(u32, &str, &str, u64)>)> = Vec::new();
        let mut no_size = Vec::new();
        let mut unknown = false;
        for &c in candidates {
            match dims.get(&c.0) {
                Some(Known::Is(Some(d))) => match parts.iter_mut().find(|p| p.0 == *d) {
                    Some(part) => part.1.push(c),
                    None => parts.push((*d, vec![c])),
                },
                Some(Known::Unknown) => unknown = true,
                _ => no_size.push(c),
            }
        }
        if unknown {
            continue;
        }
        let shared = parts.len() > 1;
        let no_size_ids: Vec<u32> = no_size.iter().map(|n| n.0).collect();
        let sets: Vec<Vec<&(u32, &str, &str, u64)>> = if no_size.is_empty() {
            parts.into_iter().map(|p| p.1).collect()
        } else if parts.is_empty() {
            vec![no_size]
        } else {
            parts.into_iter().map(|mut p| {
                p.1.extend(no_size.iter().copied());
                p.1
            }).collect()
        };
        for mut set in sets {
            if set.len() < 2 {
                continue;
            }
            // `Collections.sort(files)`: by path.
            let path = |e: &(u32, &str, &str, u64)| format!("{}/{}", e.1, e.2);
            set.sort_by(|a, b| path(a).encode_utf16().cmp(path(b).encode_utf16()));
            let ids: Vec<u32> = set.iter().map(|e| e.0).collect();
            let contents: Vec<Option<Vec<u8>>> = p.read_files(&ids, |_, b| b.map(|b| b.to_vec()));
            // Each file's group: the files of equal contents, in path order.
            let mut groups: Vec<Vec<usize>> = Vec::new();
            let mut seen = vec![false; set.len()];
            for i in 0..set.len() {
                if seen[i] || contents[i].is_none() {
                    continue;
                }
                let mut g = vec![i];
                for j in i + 1..set.len() {
                    if !seen[j] && contents[j].is_some() && contents[j] == contents[i] {
                        g.push(j);
                        seen[j] = true;
                    }
                }
                if g.len() > 1 {
                    groups.push(g);
                }
            }
            for g in groups {
                // A group of `name_<N>dp.ext` files only is allowed.
                if g.iter().all(|&i| dp_name(set[i].2).is_some()) {
                    continue;
                }
                let first_name = set[g[0]].2;
                let same_names = g.iter().all(|&i| set[i].2 == first_name);
                let issue: &'static RuleMeta = if same_names { &ICON_DUPLICATES_CONFIG } else { &ICON_DUPLICATES };
                if g.iter().any(|&i| out.ignored_at_file(issue, set[i].0)) {
                    ignored = true;
                }
                // Files without a pixel size join every part: a group of only those is found
                // (and reported) once per part.
                if shared && g.iter().all(|&i| no_size_ids.contains(&set[i].0)) {
                    continue;
                }
                let at = set[*g.last().unwrap()].0;
                if same_names {
                    let folders: Vec<&str> = g.iter().map(|&i| set[i].1).collect();
                    reports.push((issue, at, format!("The `{first_name}` icon has identical contents in the following configuration folders: {}", folders.join(", "))));
                } else {
                    let files: Vec<&str> = g.iter().map(|&i| set[i].2).collect();
                    reports.push((issue, at, format!("The following unrelated icon files have identical contents: {}", files.join(", "))));
                }
            }
        }
    }
    if !ignored {
        for (issue, at, msg) in reports {
            out.report_file(issue, at, msg);
        }
    }
}

/// Java `String.hashCode()` over UTF-16 code units, then `UnixFileSystem.hashCode(File)`
/// (`path.hashCode() ^ 1234321`), then `HashMap.hash(key)` (`h ^ (h >>> 16)`).
fn java_hashmap_bucket(abs_path: &str, cap: usize) -> usize {
    let mut h: i32 = 0;
    for cu in abs_path.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(cu as i32);
    }
    let fh = (h ^ 1234321) as u32;
    let spread = fh ^ (fh >> 16);
    (spread as usize) & (cap - 1)
}

/// Java `HashMap` table capacity after `n` insertions (initial capacity 16, load factor 0.75).
fn java_hashmap_cap(n: usize) -> usize {
    let mut cap = 16usize;
    while n > (cap * 3) / 4 {
        cap <<= 1;
    }
    cap
}

/// `ConvertToWebp`: at the largest PNG or JPEG of a `res` directory, if the project's minimum
/// SDK level is at least 18. Ties are broken by Java's `HashMap<File, Long>` bucket order so
/// greenlight reports the same file as Android lint when run in the same checkout.
fn check_convert_to_webp(p: &Project, out: &mut ProjectSink, sizes: &Sizes, min_sdk: Option<u32>) {
    if min_sdk.is_none_or(|m| m < 18) {
        return;
    }
    let mut max_len = 0u64;
    let mut tied: Vec<u32> = Vec::new();
    for &(idx, _, name, len) in &sizes.file {
        let eligible = (ends_with_ic(name, ".png") && !ends_with_ic(name, ".9.png")) || ends_with_ic(name, ".jpg") || ends_with_ic(name, ".jpeg");
        if !eligible || is_adaptive_icon_layer(icon_base_name(name)) || len == 0 {
            continue;
        }
        if len > max_len {
            max_len = len;
            tied.clear();
            tied.push(idx);
        } else if len == max_len {
            tied.push(idx);
        }
    }
    let winner = match tied.as_slice() {
        [] => return,
        &[only] => only,
        many => {
            let cap = java_hashmap_cap(sizes.file.len());
            let root = crate::paths::canonical(&p.root).unwrap_or_else(|_| p.root.clone());
            *many
                .iter()
                .min_by(|&&a, &&b| {
                    let pa = root.join(p.path(a));
                    let pb = root.join(p.path(b));
                    let ba = java_hashmap_bucket(&pa.to_string_lossy(), cap);
                    let bb = java_hashmap_bucket(&pb.to_string_lossy(), cap);
                    ba.cmp(&bb).then_with(|| p.path(a).cmp(p.path(b)))
                })
                .unwrap()
        }
    };
    out.report_file(
        &CONVERT_TO_WEBP,
        winner,
        "One or more images in this project can be converted to the WebP format which typically results in smaller file sizes, even for lossless conversion",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(ends_with_ic("a.PNG", ".png"));
        assert!(ends_with_ic("a.gıf", ".gif"));
        assert!(ends_with_ic("a.GİF", ".gif"));
        assert!(!ends_with_ic("png", ".png"));
        assert!(!ends_with_ic("a.pn", ".png"));
        assert_eq!(lint_base_name(".svn"), ".svn");
        assert_eq!(icon_base_name(".svn"), "");
        assert_eq!(lint_base_name("a.9.png"), "a");
        assert_eq!(format_list(&["a", "b", "c"], 2), "a, b... (1 more)");
        assert_eq!(format_list(&["a", "b"], 2), "a, b");
        assert_eq!(name_intersection(&["a.png", "b.png"], &["a.xml"]), vec!["a.png", "a.xml"]);
        assert_eq!(name_differences(&["a.png", "b.png"], &["a.xml"]), vec!["b.png"]);
        assert!(is_density_folder("drawable-hdpi", false));
        assert!(!is_density_folder("drawable-hdpi-v21", false));
        assert!(!is_density_folder("mipmap-hdpi", false));
        assert!(!is_density_folder("drawable-ldpi", false));
        assert!(is_density_folder("drawable-ldpi", true));
    }
}
