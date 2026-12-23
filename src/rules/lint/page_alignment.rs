//! lint's `PageAlignmentDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PageAlignmentDetector.kt`; the ELF reader is
//! sdk-common's `com/android/ide/common/pagealign/PageAlignUtils.kt`.
//! Issues:
//! - Aligned16KB: Native library dependency not 16 KB aligned (gradle, version catalog)
//!
//! The native libraries are those of the AARs the build model names, in a module's own
//! declarations and in the catalog; where lint reports each is `dependency_detector`'s. A library
//! no file of the project names is reported at its `.so` in the Gradle cache, by lint only.

use super::dependency_detector::{self as deps, Contents};
use crate::rules::prelude::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const IMPLEMENTED: bool = true;

pub static ALIGNED_16KB: RuleMeta = RuleMeta {
    id: "Aligned16KB",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&ALIGNED_16KB];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File]
    }

    fn gradle_node(&self, f: &KtFile, _: u32, out: &mut Sink) {
        deps::note_declarations(f, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        deps::report(p, out, &ALIGNED_16KB, known_safe, inspect);
    }
}

/// The last version of each library on Google's Maven repository with a library that is not aligned
/// (`isDependencyKnownSafe`, lint 9.6). Every other library of the groups below is fine.
static LAST_BROKEN: &[(&str, &str, &str)] = &[
    ("androidx.appsearch", "appsearch-local-storage", "1.1.0-alpha03"),
    ("androidx.datastore", "datastore-core-android", "1.1.0-beta01"),
    ("androidx.graphics", "graphics-core", "1.0.0-beta01"),
    ("androidx.graphics", "graphics-path", "1.0.0-beta02"),
    ("androidx.tracing", "tracing-perfetto-binary", "1.0.0"),
    ("com.crashlytics.sdk.android", "crashlytics-ndk", "2.1.1"),
    ("com.google.ai.edge.litert", "litert-gpu", "1.0.1"),
    ("com.google.ai.edge.litert", "litert", "1.0.1"),
    ("com.google.android.games", "memory-advice", "0.24"),
    ("com.google.android.gms", "play-services-tflite-java", "16.2.0-beta02"),
    ("com.google.android.gms", "play-services-vision-face-contour-internal", "16.1.0"),
    ("com.google.android.gms", "play-services-vision-image-labeling-internal", "16.1.0"),
    ("com.google.android.libraries.navigation", "navigation", "5.2.5"),
    ("com.google.ar", "core", "1.42.0"),
    ("com.google.ar.sceneform", "animation", "1.17.1"),
    ("com.google.ar.sceneform", "assets", "1.17.1"),
    ("com.google.ar.sceneform", "core", "1.17.1"),
    ("com.google.ar.sceneform", "filament-android", "1.17.1"),
    ("com.google.firebase", "firebase-crashlytics-ndk", "19.0.1"),
    ("com.google.firebase", "firebase-ml-natural-language-language-id-model", "20.0.8"),
    ("com.google.firebase", "firebase-ml-natural-language-smart-reply-model", "20.0.8"),
    ("com.google.firebase", "firebase-ml-natural-language-translate-model", "20.0.9"),
    ("com.google.firebase", "firebase-ml-vision-barcode-model", "16.1.2"),
    ("com.google.firebase", "firebase-ml-vision-internal-vkp", "17.0.2"),
    ("com.google.mediapipe", "solution-core", "0.10.20"),
    ("com.google.mediapipe", "tasks-audio", "0.20230731"),
    ("com.google.mediapipe", "tasks-genai", "0.10.20"),
    ("com.google.mediapipe", "tasks-text", "0.20230731"),
    ("com.google.mediapipe", "tasks-vision-image-generator", "0.10.20"),
    ("com.google.mediapipe", "tasks-vision", "0.20230731"),
    ("com.google.mlkit", "barcode-scanning", "17.2.0"),
    ("com.google.mlkit", "digital-ink-recognition", "18.1.0"),
    ("com.google.mlkit", "entity-extraction", "16.0.0-beta5"),
    ("com.google.mlkit", "language-id", "17.0.5"),
    ("com.google.mlkit", "mediapipe-internal", "17.0.0-beta9"),
    ("com.google.mlkit", "smart-reply", "17.0.3"),
    ("com.google.mlkit", "text-recognition-bundled-common", "16.0.0"),
    ("com.google.mlkit", "translate", "17.0.2"),
    ("com.google.mlkit", "vision-internal-vkp", "18.2.2"),
    ("org.chromium.net", "cronet-embedded", "119.6045.31"),
];

/// `isDependencyKnownSafe`.
fn known_safe(group: &str, name: &str, version: &str) -> Option<bool> {
    match LAST_BROKEN.iter().find(|(g, n, _)| *g == group && *n == name) {
        Some((_, _, last)) => deps::compare_versions(version, last).map(|o| o.is_gt()),
        None => Some(deps::is_googles(group)),
    }
}

/// `getIncidentsFromAndroidLibrary`: the first native library with a segment that is not aligned.
fn inspect(folder: &Path, coordinates: &str) -> Contents {
    let jni = folder.join("jni");
    if !jni.is_dir() {
        return Contents::Clean;
    }
    let sorted = |dir: &Path| -> Option<Vec<PathBuf>> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>().ok()?;
        // `File.compareTo`: the paths' strings, in UTF-16 order.
        files.sort_by(|a, b| a.to_string_lossy().encode_utf16().cmp(b.to_string_lossy().encode_utf16()));
        Some(files)
    };
    let Some(abis) = sorted(&jni) else { return Contents::Unknown };
    for abi in abis {
        // lint fails on a file beside the ABIs' directories.
        let Some(files) = sorted(&abi) else { return Contents::Unknown };
        for file in files.iter().filter(|f| f.is_file()) {
            match unaligned(file) {
                Ok(false) => {}
                Ok(true) => {
                    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    return Contents::Problem(format!("The native library `{}/{}` (from `{coordinates}`) is not 16 KB aligned", name(&abi), name(file)));
                }
                Err(_) => return Contents::Unknown,
            }
        }
    }
    Contents::Clean
}

const PT_LOAD: u32 = 1;
const PAGE_16K: i64 = 16384;

/// Whether the ELF file has a `LoadSectionNotAligned` problem (`readElfAlignmentProblems`): the
/// smallest alignment of its loaded segments is not a multiple of 16 KB. Only 64-bit
/// little-endian files are read; of one that is cut off, the segments before the cut.
fn unaligned(file: &Path) -> std::io::Result<bool> {
    let mut f = File::open(file)?;
    let mut head = [0u8; 64];
    if read_up_to(&mut f, &mut head)? < head.len() || !head.starts_with(b"\x7fELF\x02\x01") {
        return Ok(false);
    }
    let short = |at: usize| i16::from_le_bytes([head[at], head[at + 1]]);
    let phoff = long(&head, 32);
    let shoff = long(&head, 40);
    let (phentsize, phnum, shnum) = (short(54), short(56), short(60));
    // The file is read once from start to end, the table that comes first first: a segment table
    // that starts inside the section table is not read, nor one inside the header.
    let sections = (64..phoff).contains(&shoff) && shnum > 0;
    if phoff < 64 || sections && shoff.saturating_add(i64::from(shnum) * i64::from(short(58))) > phoff {
        return Ok(false);
    }
    f.seek(SeekFrom::Start(phoff as u64))?;
    let mut table = std::io::BufReader::new(f);
    let mut entry = vec![0u8; usize::try_from(phentsize).unwrap_or(0).max(56)];
    let mut smallest: Option<i64> = None;
    for _ in 0..phnum {
        // What an entry has past the 56 bytes lint reads may be cut off.
        if read_up_to(&mut table, &mut entry)? < 56 {
            break;
        }
        if u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) == PT_LOAD {
            let align = long(&entry, 48);
            smallest = Some(smallest.map_or(align, |s| s.min(align)));
        }
    }
    Ok(smallest.is_some_and(|a| a % PAGE_16K != 0))
}

fn long(bytes: &[u8], at: usize) -> i64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&bytes[at..at + 8]);
    i64::from_le_bytes(b)
}

/// Fills `buf` as far as the file goes.
fn read_up_to(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}
