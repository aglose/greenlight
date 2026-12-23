//! Tests of the annotation readers and of the API database: on data made here, and on the
//! Android SDK and the jars of the Gradle cache where this machine has them (a test whose data
//! is not there passes without checking anything). `GREENLIGHT_TEST_JAVAP=<a JDK's javap>` also
//! compares the annotations read from class files with what `javap -v` prints.

use super::super::annotations::{parse_external, ExtPackage};
use super::super::apidb::{ApiDb, ApiVersion};
use super::super::classfile::ClassFile;
use super::super::{Ann, AnnSource, AnnValue, Classpath, Const, Jars, MemberAnns};
use super::{android_jar, gradle_artifact, scratch_dir, stdlib};
use std::path::{Path, PathBuf};

fn member<'a>(anns: &'a super::super::ClassAnns, name: &str, desc: &str) -> &'a MemberAnns {
    anns.members.iter().flatten().find(|m| &*m.name == name && &*m.desc == desc).unwrap_or_else(|| panic!("no member {name}{desc}"))
}

fn ann<'a>(list: &'a [Ann], fq: &str) -> &'a Ann {
    list.iter().find(|a| &*a.fq == fq).unwrap_or_else(|| panic!("no @{fq} among {list:?}"))
}

#[test]
fn external_annotation_files() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<root>
  <!-- a comment with <item name="x.C void no()"> in it -->
  <item name="a.b.C">
    <annotation name="androidx.annotation.RestrictTo"><val name="value" val="{androidx.annotation.RestrictTo.Scope.LIBRARY}" /></annotation>
  </item>
  <item name="a.b.C FIELD">
    <annotation name="androidx.annotation.IntRange"><val name="from" val="-1" /><val name="to" val="0x10" /></annotation>
  </item>
  <item name="a.b.C java.util.List&lt;java.lang.String&gt; names(java.util.Map&lt;K,? extends V&gt;, int...) 1">
    <annotation name="androidx.annotation.IntDef">
      <val name="value" val="{a.b.C.ONE, 2, a.b.C.THREE}" />
      <val name="flag" val="true" />
    </annotation>
  </item>
  <item name="a.b.C.Inner Inner(java.lang.String, float)">
    <annotation name="androidx.annotation.RequiresPermission">
      <val name="anyOf" val="{&quot;p.ONE&quot;, &quot;p,\&quot;TWO&quot;}" />
    </annotation>
    <annotation name="androidx.annotation.FloatRange"><val name="from" val="0.5" /><val val="1e3f" /></annotation>
    <annotation name="androidx.annotation.UiThread"/>
  </item>
  <item name="a.b.C boolean odd(int) x"><annotation name="no.Such"/></item>
  <item name="a.b.C boolean empty()"></item>
</root>"#;
    let mut pkg = ExtPackage::default();
    parse_external(xml, &mut pkg);
    let dump = format!("{:?}", pkg.debug_items());
    let expect = [
        r#"("a.b.C", "Class", None, ["androidx.annotation.RestrictTo(value=Array([Ref(\"androidx.annotation.RestrictTo.Scope.LIBRARY\")]))"])"#,
        r#"("a.b.C", "Field(FIELD)", None, ["androidx.annotation.IntRange(from=Int(-1),to=Int(16))"])"#,
        r#"("a.b.C", "Method(names|java.util.Map,int...|false)", Some(1), ["androidx.annotation.IntDef(value=Array([Ref(\"a.b.C.ONE\"), Int(2), Ref(\"a.b.C.THREE\")]),flag=Bool(true))"])"#,
        r#"("a.b.C.Inner", "Method(Inner|java.lang.String,float|true)", None, ["androidx.annotation.RequiresPermission(anyOf=Array([Str(\"p.ONE\"), Str(\"p,\\\"TWO\")]))", "androidx.annotation.FloatRange(from=Float(0.5),value=Float(1000.0))", "androidx.annotation.UiThread()"])"#,
    ];
    for e in expect {
        assert!(dump.contains(e), "missing {e}\nin {dump}");
    }
    // The item with a parameter that is no number, and the one without annotations, are not there.
    assert_eq!(pkg.debug_items().len(), 4, "{dump}");
}

#[test]
fn annotations_of_class_files() {
    let Some(jar) = gradle_artifact("androidx.collection", "collection-jvm", "jar") else { return };
    let Some(annotation) = gradle_artifact("androidx.annotation", "annotation-jvm", "jar") else { return };
    let Some(stdlib) = stdlib() else { return };
    let cp = Classpath::open(&[jar, annotation, stdlib]);
    // A Kotlin class: its members are found by what the metadata says they compile to.
    let class = cp.class("androidx.collection.LruCache").expect("LruCache");
    let anns = cp.class_anns("androidx.collection.LruCache").expect("LruCache's annotations");
    assert_eq!(&*anns.internal, "androidx/collection/LruCache");
    assert_eq!(anns.members.len(), class.members.len());
    let ctor = member(&anns, "<init>", "(I)V");
    let range = ann(&ctor.params[0], "androidx.annotation.IntRange");
    assert_eq!(range.source, AnnSource::Invisible);
    assert_eq!(range.value("from"), Some(&AnnValue::Int(1)));
    assert_eq!(range.value("to"), Some(&AnnValue::Int(2147483647)));
    // Each member is in the place of the `Class`'s member it is.
    for (m, a) in class.members.iter().zip(&anns.members) {
        if let Some(a) = a {
            match m.kind {
                super::super::CallableKind::Ctor => assert_eq!(&*a.name, "<init>"),
                super::super::CallableKind::Fun => assert!(a.name.starts_with(&*m.name), "{} is {}", m.name, a.name),
                _ => {}
            }
        }
    }
    let callable = |m: &super::super::Callable| m.kind == super::super::CallableKind::Fun || m.kind == super::super::CallableKind::Ctor;
    assert!(class.members.iter().zip(&anns.members).all(|(m, a)| !callable(m) || a.is_some()), "every function and constructor has its method");
    // An annotation interface: its retention, and its elements' defaults.
    let range = cp.class_anns("androidx.annotation.IntRange").expect("IntRange");
    assert_eq!(range.defaults, vec![("from".into(), AnnValue::Int(i64::MIN)), ("to".into(), AnnValue::Int(i64::MAX))]);
    let retention = ann(&range.anns, "java.lang.annotation.Retention");
    assert_eq!(retention.value("value"), Some(&AnnValue::Enum("java.lang.annotation.RetentionPolicy".into(), "CLASS".into())));
    assert_eq!(retention.source, AnnSource::Visible);
    let scope = cp.class_anns("androidx.annotation.RestrictTo").expect("RestrictTo");
    assert!(scope.defaults.is_empty(), "RestrictTo's value has no default");
    // A top-level function: the facade it is in.
    let tops = cp.callable_anns("kotlin.collections", "listOf");
    assert_eq!(tops.len(), cp.callables("kotlin.collections", "listOf").len());
    assert!(!tops.is_empty());
    for t in tops.iter() {
        let t = t.as_ref().expect("listOf's method");
        assert!(t.facade.starts_with("kotlin/collections/CollectionsKt__Collections"), "{}", t.facade);
        assert_eq!(&*t.member.name, "listOf");
    }
    // Not a class, and a file facade, have none.
    assert!(cp.class_anns("androidx.collection.NoSuchClass").is_none());
    assert!(cp.class_anns("kotlin.collections.CollectionsKt").is_none());
}

#[test]
fn annotations_of_the_sdk() {
    let Some(jar) = android_jar() else { return };
    if !jar.with_file_name("data").join("annotations.zip").exists() {
        return;
    }
    let cp = Classpath::open(std::slice::from_ref(&jar));
    let class = cp.class("android.content.Context").expect("Context");
    let context = cp.class_anns("android.content.Context").expect("Context's annotations");
    assert_eq!(context.members.len(), class.members.len());
    assert!(context.members.iter().all(|m| m.is_some()), "every member of a Java class has its field or method");
    // From the external annotations: on a method, with a value.
    let check = member(&context, "checkCallingPermission", "(Ljava/lang/String;)I");
    let result = ann(&check.anns, "androidx.annotation.CheckResult");
    assert_eq!(result.source, AnnSource::External);
    assert_eq!(result.value("suggest"), Some(&AnnValue::Str("#enforceCallingPermission(String,String)".into())));
    // On a parameter, naming constants.
    let view = cp.class_anns("android.view.View").expect("View's annotations");
    let visibility = member(&view, "setVisibility", "(I)V");
    let def = ann(&visibility.params[0], "androidx.annotation.IntDef");
    let names = |n: &str| AnnValue::Ref(format!("android.view.View.{n}").into());
    assert_eq!(def.value("value"), Some(&AnnValue::Array(vec![names("VISIBLE"), names("INVISIBLE"), names("GONE")])));
    // The constants' values are the fields'.
    assert_eq!(member(&view, "VISIBLE", "I").constant, Some(Const::Int(0)));
    assert_eq!(member(&view, "INVISIBLE", "I").constant, Some(Const::Int(4)));
    assert_eq!(member(&view, "GONE", "I").constant, Some(Const::Int(8)));
    // A varargs method, and one with type arguments in the file's signature.
    let get_string = member(&context, "getString", "(I[Ljava/lang/Object;)Ljava/lang/String;");
    ann(&get_string.params[0], "androidx.annotation.StringRes");
    let color = cp.class_anns("android.graphics.Color").expect("Color's annotations");
    let argb = member(&color, "argb", "(IIII)I");
    ann(&argb.anns, "androidx.annotation.ColorInt");
    for p in &argb.params {
        let range = ann(p, "androidx.annotation.IntRange");
        assert_eq!((range.value("from"), range.value("to")), (Some(&AnnValue::Int(0)), Some(&AnnValue::Int(255))));
    }
    // A nested class is under its own name in its package's file.
    let builder = cp.class_anns("android.app.Notification.Builder").expect("Notification.Builder");
    assert_eq!(&*builder.internal, "android/app/Notification$Builder");
    assert!(builder.members.iter().flatten().any(|m| m.anns.iter().chain(m.params.iter().flatten()).any(|a| a.source == AnnSource::External)));
    // A string constant.
    let manifest = cp.class_anns("android.Manifest.permission").expect("Manifest.permission");
    assert_eq!(member(&manifest, "CAMERA", "Ljava/lang/String;").constant, Some(Const::Str("android.permission.CAMERA".into())));
}

/// Everything `class_anns` and the like say of a few things, as text.
/// The names within reach of an annotation: what carries it in the SDK's external annotations
/// and in class files, kept between runs, and not made where it cannot be kept.
#[test]
fn annotated_names_of_the_sdk() {
    let Some(jar) = android_jar() else { return };
    if !jar.with_file_name("data").join("annotations.zip").exists() {
        return;
    }
    let wanted = ["CheckResult", "java.lang.Deprecated"];
    // Without a place to keep it, no list: every name may be annotated.
    let plain = Classpath::open(std::slice::from_ref(&jar));
    let none = plain.annotated_names(&wanted);
    assert!(!none.complete && none.may_have("anything"));
    let dir = std::env::temp_dir().join(format!("greenlight-test-{}-names", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cold = Classpath::open_cached(std::slice::from_ref(&jar), Some(&dir));
    let names = cold.annotated_names(&wanted);
    assert!(names.complete);
    // `@CheckResult` in the external annotations; `@Deprecated` in the class files, on a
    // method, a field and a constructor (under its class's name).
    for name in ["checkCallingPermission", "intersect", "extractAlpha", "getDrawable", "ACTION_DEVICE_STORAGE_LOW", "Date"] {
        assert!(names.may_have(name), "{name}");
    }
    for name in ["checkSelfPermission", "noSuchName"] {
        assert!(!names.may_have(name), "{name}");
    }
    assert!(cold.save());
    let warm = Classpath::open_cached(std::slice::from_ref(&jar), Some(&dir));
    assert_eq!(*warm.annotated_names(&wanted), *names);
    assert!(!warm.opened(), "the list is read from what was kept");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prefetch_annotated_names_matches_individual_and_inflates_once() {
    let Some(jar) = android_jar() else { return };
    if !jar.with_file_name("data").join("annotations.zip").exists() {
        return;
    }
    let sets: [&[&str]; 4] = [
        &["CheckResult", "CheckReturnValue"],
        &["java.lang.Deprecated"],
        &["RequiresPermission"],
        &["IntRange", "FloatRange", "Size"],
    ];

    let dir_sep = std::env::temp_dir().join(format!("greenlight-test-{}-names-sep", std::process::id()));
    let dir_batch = std::env::temp_dir().join(format!("greenlight-test-{}-names-batch", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_sep);
    let _ = std::fs::remove_dir_all(&dir_batch);

    let sep = Classpath::open_cached(std::slice::from_ref(&jar), Some(&dir_sep));
    let expected: Vec<_> = sets.iter().map(|s| sep.annotated_names(s)).collect();
    let sep_inflated = sep.stats().bytes_inflated;

    let batch = Classpath::open_cached(std::slice::from_ref(&jar), Some(&dir_batch));
    batch.prefetch_annotated_names(&sets);
    let batch_inflated = batch.stats().bytes_inflated;
    for (s, exp) in sets.iter().zip(&expected) {
        assert_eq!(*batch.annotated_names(s), **exp, "batch result differed for {s:?}");
    }
    // Single-pass batch should inflate no more than sequential bloom-filtered passes on one
    // `Classpath`, and far less than 4 independent cold archive passes.
    let mut indep_inflated = 0u64;
    for (i, s) in sets.iter().enumerate() {
        let d = std::env::temp_dir().join(format!("greenlight-test-{}-names-indep-{i}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let c = Classpath::open_cached(std::slice::from_ref(&jar), Some(&d));
        let _ = c.annotated_names(s);
        indep_inflated += c.stats().bytes_inflated;
        let _ = std::fs::remove_dir_all(&d);
    }
    assert!(
        batch_inflated <= sep_inflated && batch_inflated * 2 < indep_inflated,
        "expected batch inflation ({batch_inflated}) <= bloom-filtered sequential ({sep_inflated}) and << 4 independent cold passes ({indep_inflated})"
    );
    assert!(batch.save());
    let warm = Classpath::open_cached(std::slice::from_ref(&jar), Some(&dir_batch));
    warm.prefetch_annotated_names(&sets);
    assert!(!warm.opened(), "warm prefetch must read from cache without opening archives");
    for (s, exp) in sets.iter().zip(&expected) {
        assert_eq!(*warm.annotated_names(s), **exp);
    }

    let _ = std::fs::remove_dir_all(&dir_sep);
    let _ = std::fs::remove_dir_all(&dir_batch);
}

fn annotation_answers(cp: &Classpath) -> Vec<String> {
    let mut out = Vec::new();
    for fq in ["android.content.Context", "android.view.View", "android.app.Notification.Builder", "android.graphics.Color", "androidx.collection.LruCache", "androidx.annotation.IntRange", "kotlin.Pair", "no.Such"] {
        out.push(format!("{fq}: {:?}", cp.class_anns(fq)));
    }
    for (package, name) in [("kotlin.collections", "listOf"), ("kotlin.text", "format"), ("kotlin.io", "println"), ("kotlin", "nothing")] {
        out.push(format!("{package}.{name}: {:?}", cp.callable_anns(package, name)));
    }
    for package in ["android.view", "kotlin.collections", "androidx.annotation", "no.such"] {
        out.push(format!("{package}: {:?}", cp.package_anns(package)));
    }
    out
}

#[test]
fn kept_annotations_are_the_archives_annotations() {
    let Some(jar) = android_jar() else { return };
    let Some(stdlib) = stdlib() else { return };
    let mut entries = vec![jar, stdlib];
    entries.extend(gradle_artifact("androidx.collection", "collection-jvm", "jar"));
    entries.extend(gradle_artifact("androidx.annotation", "annotation-jvm", "jar"));
    let dir = scratch_dir("annotations");
    let direct = annotation_answers(&Classpath::open(&entries));
    // The run that fills the file, the run that reads it, and one more.
    let cold = Classpath::open_cached(&entries, Some(&dir));
    assert_eq!(annotation_answers(&cold), direct);
    assert!(cold.opened());
    assert!(cold.save());
    for _ in 0..2 {
        let warm = Classpath::open_cached(&entries, Some(&dir));
        assert_eq!(annotation_answers(&warm), direct);
        assert!(!warm.opened(), "a warm run opens no archive");
        assert!(!warm.save(), "and has nothing to add");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

type Listed = (Vec<String>, Vec<(Vec<String>, Vec<String>)>);

/// What `javap -v -p` prints of the annotations of some classes of a jar (named as their files
/// are, without `.class`), each in turn: the class's, then for each field and method in the
/// file's order its own and, flattened, its parameters'. Names with dots.
fn javap_annotations(javap: &Path, jar: &Path, classes: &[String]) -> Option<Vec<Listed>> {
    let urls = classes.iter().map(|c| format!("jar:file://{}!/{c}.class", jar.display()));
    let out = std::process::Command::new(javap).arg("-v").arg("-p").args(urls).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.starts_with("Classfile ") && !lines.is_empty() {
            found.push(javap_class(&lines)?);
            lines.clear();
        }
        lines.push(line);
    }
    found.push(javap_class(&lines)?);
    Some(found)
}

fn javap_class(lines: &[&str]) -> Option<Listed> {
    let mut class_anns = Vec::new();
    let mut members: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    // 0: not in annotations; 1: a declaration's; 2: its parameters'.
    let mut section = 0;
    let mut in_body = false;
    let mut after_body = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if line == "{" {
            in_body = true;
        } else if line == "}" {
            in_body = false;
            after_body = true;
            section = 0;
        } else if in_body && trimmed.starts_with("descriptor: ") {
            members.push((Vec::new(), Vec::new()));
            section = 0;
        } else if trimmed == "RuntimeVisibleAnnotations:" || trimmed == "RuntimeInvisibleAnnotations:" {
            section = 1;
        } else if trimmed == "RuntimeVisibleParameterAnnotations:" || trimmed == "RuntimeInvisibleParameterAnnotations:" {
            section = 2;
        } else if trimmed.ends_with(':') && !trimmed.starts_with("parameter ") && !trimmed.contains(' ') {
            // Another attribute.
            section = 0;
        } else if section > 0 {
            // `0: #25(#26=s#27)`, then the annotation's type on the next line.
            let head = trimmed.split_once(": #").filter(|(n, rest)| n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty() && rest.ends_with(')'));
            if let (Some(_), Some(next)) = (head, lines.get(i + 1)) {
                let name = next.trim().trim_end_matches('(').replace('$', ".");
                if name != "kotlin.Metadata" {
                    match (in_body, after_body, section) {
                        (true, _, 1) => members.last_mut()?.0.push(name),
                        (true, _, _) => members.last_mut()?.1.push(name),
                        (false, true, 1) => class_anns.push(name),
                        _ => {}
                    }
                }
                i += 1;
            }
        }
        i += 1;
    }
    Some((class_anns, members))
}

#[test]
fn annotations_agree_with_javap() {
    let Some(javap) = std::env::var_os("GREENLIGHT_TEST_JAVAP").map(PathBuf::from) else { return };
    let mut jars: Vec<PathBuf> = Vec::new();
    jars.extend(gradle_artifact("androidx.collection", "collection-jvm", "jar"));
    jars.extend(gradle_artifact("androidx.annotation", "annotation-jvm", "jar"));
    jars.extend(stdlib());
    jars.extend(android_jar());
    let (mut classes, mut annotations) = (0, 0);
    for jar in &jars {
        let cp = Jars::open(std::slice::from_ref(jar));
        let names = cp.class_file_names();
        // A sample spread over the archive, in one run of javap.
        let step = (names.len() / 150).max(1);
        let prefix = if jar.extension().is_some_and(|e| e == "jmod") { "classes/" } else { "" };
        let sample: Vec<&String> = names.iter().step_by(step).map(|(_, n)| n).collect();
        let paths: Vec<String> = sample.iter().map(|n| format!("{prefix}{}", n.replace('.', "/"))).collect();
        let Some(listed) = javap_annotations(&javap, jar, &paths) else { panic!("javap failed on {}", jar.display()) };
        assert_eq!(listed.len(), sample.len());
        for (name, (theirs_class, theirs)) in sample.into_iter().zip(listed) {
            let bytes = cp.class_bytes(name).expect("class bytes");
            let file = ClassFile::parse(&bytes).expect("class file");
            let ours_class: Vec<String> = file.class_annotations().expect("class annotations").iter().map(|a| a.fq.to_string()).collect();
            let ours: Vec<(Vec<String>, Vec<String>)> = file
                .annotated_members()
                .expect("members")
                .iter()
                .map(|m| (m.anns.iter().map(|a| a.fq.to_string()).collect(), m.params.iter().flatten().map(|a| a.fq.to_string()).collect()))
                .collect();
            // javap lists the visible ones and then the invisible ones, as is done here.
            assert_eq!(ours_class, theirs_class, "{name}: class annotations");
            assert_eq!(ours, theirs, "{name}: member annotations");
            classes += 1;
            annotations += ours_class.len() + ours.iter().map(|(a, p)| a.len() + p.len()).sum::<usize>();
        }
    }
    println!("javap: {classes} classes, {annotations} annotations agree");
    assert!(jars.is_empty() || classes > 0);
}

const API_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<api version="3">
	<sdk id="30" shortname="R-ext" name="R Extensions" reference="android/os/Build$VERSION_CODES$R"/>
	<class name="java/lang/Object" since="1">
		<method name="&lt;init>()V"/>
		<method name="toString()Ljava/lang/String;"/>
	</class>
	<class name="p/Base" since="1">
		<extends name="java/lang/Object"/>
		<method name="&lt;init>()V"/>
		<method name="old()V" deprecated="9"/>
		<method name="gone()V" removed="12"/>
		<method name="later(I)V" since="5"/>
		<field name="BASE"/>
	</class>
	<class name="p/Face" since="7">
		<method name="face()V"/>
		<method name="newer()V" since="21"/>
		<field name="FACE"/>
	</class>
	<class name="p/Sub" since="3" deprecated="30">
		<extends name="p/Base"/>
		<implements name="p/Face" since="10"/>
		<method name="&lt;init>(I)V" since="4"/>
		<method name="own()V"/>
		<method name="later(I)V" since="8"/>
		<method name="face()V" since="15"/>
		<field name="OWN" since="36.1"/>
	</class>
	<class name="p/Sub$Inner" since="33" sdks="30:4,0:33">
		<extends name="p/Sub" since="34"/>
		<method name="ext()V" sdks="30:6,0:34"/>
	</class>
	<class name="q/Lone" since="2" removed="20">
		<extends name="no/Such"/>
		<method name="m()V"/>
	</class>
</api>"#;

/// The answers the test file must give, by whichever way it is read.
fn check_small_database(db: &ApiDb) {
    let v = |major: u16| ApiVersion::new(major, 0);
    let since = |i: Option<super::super::ApiInfo>| i.map(|i| i.since);
    assert!(db.available());
    // Classes, by any spelling.
    assert_eq!(since(db.class("p/Sub")), Some(v(3)));
    assert_eq!(since(db.class("p.Sub.Inner")), Some(v(33)));
    assert_eq!(since(db.class("p/Sub$Inner")), Some(v(33)));
    assert_eq!(db.class("p/Sub").unwrap().deprecated, Some(v(30)));
    assert_eq!(db.class("q.Lone").unwrap().removed, Some(v(20)));
    assert_eq!(db.class("p/Nope"), None);
    assert_eq!(db.method("p/Nope", "m", "()V"), None);
    // A member whose levels are the class's is not kept: the class's level, and no more.
    let own = db.method("p/Sub", "own", "()V").unwrap();
    assert_eq!((own.since, own.deprecated, own.removed), (v(3), None, None));
    // So is one nobody has heard of.
    assert_eq!(since(db.method("p/Sub", "nonsense", "(J)V")), Some(v(3)));
    // Inherited: the lower of the class's own and the supertype's, where a supertype counts no
    // earlier than it became one, and nothing earlier than... the member's own level.
    assert_eq!(since(db.method("p/Sub", "later", "(I)V")), Some(v(5)));
    assert_eq!(since(db.method("p/Sub", "face", "()V")), Some(v(10)));
    assert_eq!(since(db.method("p/Sub", "newer", "()V")), Some(v(21)));
    assert_eq!(since(db.field("p/Sub", "FACE")), Some(v(10)));
    assert_eq!(since(db.field("p/Sub", "BASE")), Some(v(3)));
    assert_eq!(since(db.field("p/Base", "BASE")), Some(v(1)));
    assert_eq!(since(db.field("p/Sub", "OWN")), Some(ApiVersion::new(36, 1)));
    assert_eq!(format!("{}", db.field("p/Sub", "OWN").unwrap().since), "36.1");
    // The result's type does not count.
    assert_eq!(since(db.method("p/Sub", "later", "(I)Ljava/lang/Object;")), Some(v(5)));
    // Constructors are not inherited.
    assert_eq!(since(db.method("p/Sub", "<init>", "(I)V")), Some(v(4)));
    assert_eq!(since(db.method("p/Sub", "<init>", "()V")), Some(v(3)));
    // Deprecation is the member's own and the class's, the earlier; removal is inherited.
    assert_eq!(db.method("p/Base", "old", "()V").unwrap().deprecated, Some(v(9)));
    assert_eq!(db.method("p/Sub", "old", "()V").unwrap().deprecated, None);
    assert_eq!(db.method("p/Base", "gone", "()V").unwrap().removed, Some(v(12)));
    assert_eq!(db.method("p/Sub", "gone", "()V").unwrap().removed, Some(v(12)));
    // Extension SDKs.
    let ext = db.method("p/Sub$Inner", "ext", "()V").unwrap();
    assert_eq!(ext.sdks.as_deref(), Some("30:6,0:34"));
    assert_eq!(db.class("p/Sub$Inner").unwrap().sdks.as_deref(), Some("30:4,0:33"));
    // Inherited into a class of an extension SDK from one that is in none, and newer than it:
    // in Android alone, since that level.
    let inherited = db.field("p/Sub$Inner", "OWN").unwrap();
    assert_eq!((inherited.since, inherited.sdks.as_deref()), (ApiVersion::new(36, 1), Some("0:36.1")));
    assert_eq!(db.extension_sdks().len(), 1);
    assert_eq!(db.extension_sdks()[0].reference.as_deref(), Some("android.os.Build.VERSION_CODES.R"));
    // Casts: since the supertype became one, if that was later than the class.
    assert_eq!(since(db.valid_cast("p/Sub", "p/Face")), Some(v(10)));
    assert_eq!(since(db.valid_cast("p/Sub", "p/Base")), Some(v(3)));
    assert_eq!(since(db.valid_cast("p/Sub$Inner", "p/Sub")), Some(v(34)));
    assert_eq!(db.valid_cast("p/Sub", "p/Nope"), None);
    assert!(db.has_package("p") && db.has_package("q") && !db.has_package("r"));
}

/// With no cache directory, a process compiles a file once, for as long as it stays what it was; one
/// whose date says nothing is compiled each time, and still answers.
#[test]
fn api_database_in_memory_is_shared() {
    use std::time::{Duration, SystemTime};
    let dir = scratch_dir("apidb-shared");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dated = |name: &str, xml: &str, date: SystemTime| {
        let path = dir.join(name);
        std::fs::write(&path, xml).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(date).unwrap();
        path
    };
    let compiled = |xml: &std::path::Path| {
        let db = ApiDb::new(xml, None);
        check_small_database(&db);
        db.stats().1
    };
    let (hour, epoch) = (Duration::from_secs(3600), SystemTime::UNIX_EPOCH);
    let xml = dated("api-versions.xml", API_XML, SystemTime::now() - hour);
    // The unit tests of a process run at once, and one file is remembered: another test's may take
    // its place between two of these.
    assert!(compiled(&xml));
    assert!((0..50).any(|_| !compiled(&xml)));
    // Another file, and the same path with other contents.
    let other = dated("other.xml", "<api version=\"4\"></api>", SystemTime::now() - hour);
    assert_eq!(ApiDb::new(&other, None).class("p/Sub"), None);
    dated("api-versions.xml", "<api version=\"4\"></api>", SystemTime::now() - 2 * hour);
    assert_eq!(ApiDb::new(&xml, None).class("p/Sub"), None);
    let before_1970 = dated("old.xml", API_XML, epoch - 2 * hour);
    assert!(compiled(&before_1970) && compiled(&before_1970));
}

#[test]
fn api_database_small() {
    let dir = scratch_dir("apidb-small");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let xml = dir.join("api-versions.xml");
    std::fs::write(&xml, API_XML).unwrap();
    // Compiled in memory; compiled and kept; read from what was kept.
    let memory = ApiDb::new(&xml, None);
    check_small_database(&memory);
    assert_eq!(memory.stats(), (0, true));
    let cache = dir.join("cache");
    let cold = ApiDb::new(&xml, Some(&cache));
    check_small_database(&cold);
    assert!(cold.stats().1);
    let warm = ApiDb::new(&xml, Some(&cache));
    check_small_database(&warm);
    let (read, compiled) = warm.stats();
    assert!(!compiled && read > 0);
    // Moving the identical XML to another root hits the relocatable cache without recompiling.
    let moved = dir.join("other-sdk/platforms/android-35/data/api-versions.xml");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::copy(&xml, &moved).unwrap();
    let relocated = ApiDb::new(&moved, Some(&cache));
    check_small_database(&relocated);
    let (r_read, r_compiled) = relocated.stats();
    assert!(!r_compiled && r_read > 0);
    // A file cut short or changed is as good as absent: the XML is compiled again.
    let file = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "bin"))
        .unwrap();
    let bytes = std::fs::read(&file).unwrap();
    for damage in 0..3 {
        let mut b = bytes.clone();
        match damage {
            0 => b.truncate(b.len() / 2),
            1 => b[70] ^= 0x40,
            _ => {
                let at = b.len() - 9;
                b[at] ^= 1;
            }
        }
        std::fs::write(&file, &b).unwrap();
        let db = ApiDb::new(&xml, Some(&cache));
        if damage < 2 {
            check_small_database(&db);
            assert!(db.stats().1, "damage {damage}: compiled again");
        } else {
            // A damaged record is no answer, never a wrong one.
            let _ = db.class("q/Lone");
            let _ = db.class("p/Sub");
        }
        std::fs::write(&file, &bytes).unwrap();
    }
    // A missing file, and one lint would refuse, are no database.
    assert!(!ApiDb::new(&dir.join("absent.xml"), None).available());
    std::fs::write(&xml, API_XML.replace("version=\"3\"", "version=\"9\"")).unwrap();
    assert!(!ApiDb::new(&xml, None).available());
    assert!(ApiDb::compile_for_test("<nothing/>").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn api_database_of_the_sdk() {
    let Some(jar) = android_jar() else { return };
    let xml = jar.with_file_name("data").join("api-versions.xml");
    if !xml.exists() {
        return;
    }
    let dir = scratch_dir("apidb-sdk");
    let _ = std::fs::remove_dir_all(&dir);
    let v = |major: u16| ApiVersion::new(major, 0);
    let questions = |db: &ApiDb| {
        vec![
            format!("{:?}", db.class("android/app/Activity")),
            format!("{:?}", db.class("android.app.Notification.Builder")),
            format!("{:?}", db.method("android/app/Activity", "requestPermissions", "([Ljava/lang/String;I)V")),
            format!("{:?}", db.method("android/widget/TextView", "setAutofillHints", "([Ljava/lang/String;)V")),
            format!("{:?}", db.method("android/app/Activity", "getColor", "(I)I")),
            format!("{:?}", db.field("android/os/Build$VERSION_CODES", "TIRAMISU")),
            format!("{:?}", db.field("android/Manifest$permission", "ACCESS_MOCK_LOCATION")),
            format!("{:?}", db.field("android/Manifest$permission", "POST_NOTIFICATIONS")),
            format!("{:?}", db.valid_cast("android/database/Cursor", "java/io/Closeable")),
            format!("{:?}", db.valid_cast("android/animation/Animator", "java/lang/Cloneable")),
            format!("{:?}", db.class("android/adservices/adid/AdIdManager")),
            format!("{:?}", db.class("no/such/Class")),
            format!("{:?}", db.has_package("android.app")),
            format!("{:?}", db.extension_sdks().len()),
        ]
    };
    let memory = ApiDb::new(&xml, None);
    assert!(memory.available());
    // What the SDK's own documentation says of a few things.
    assert_eq!(memory.class("android/app/Activity").unwrap().since, v(1));
    assert_eq!(memory.class("android.app.Notification.Builder").unwrap().since, v(11));
    assert_eq!(memory.method("android/app/Activity", "requestPermissions", "([Ljava/lang/String;I)V").unwrap().since, v(23));
    // Inherited: `View.setAutofillHints` (26) through `TextView` (1); `Context.getColor` (23).
    assert_eq!(memory.method("android/widget/TextView", "setAutofillHints", "([Ljava/lang/String;)V").unwrap().since, v(26));
    assert_eq!(memory.method("android/app/Activity", "getColor", "(I)I").unwrap().since, v(23));
    assert_eq!(memory.field("android/os/Build$VERSION_CODES", "TIRAMISU").unwrap().since, v(33));
    assert_eq!(memory.field("android/Manifest$permission", "ACCESS_MOCK_LOCATION").unwrap().removed, Some(v(23)));
    assert_eq!(memory.field("android/Manifest$permission", "POST_NOTIFICATIONS").unwrap().since, v(33));
    // `Cursor` is `Closeable` since 16.
    assert_eq!(memory.valid_cast("android/database/Cursor", "java/io/Closeable").unwrap().since, v(16));
    assert!(memory.class("android/adservices/adid/AdIdManager").unwrap().sdks.is_some());
    assert!(memory.has_package("android.app") && !memory.has_package("android.nope"));
    let direct = questions(&memory);
    let start = std::time::Instant::now();
    let cold = ApiDb::new(&xml, Some(&dir));
    assert_eq!(questions(&cold), direct);
    let cold_time = start.elapsed();
    let file = std::fs::read_dir(&dir).unwrap().flatten().next().unwrap().path();
    let size = std::fs::metadata(&file).unwrap().len();
    let start = std::time::Instant::now();
    let warm = ApiDb::new(&xml, Some(&dir));
    assert_eq!(questions(&warm), direct);
    let (read, compiled) = warm.stats();
    assert!(!compiled);
    println!(
        "api database: {} bytes of XML compiled to {size} in {:.1} ms; the warm run read {read} bytes in {:.2} ms",
        std::fs::metadata(&xml).unwrap().len(),
        cold_time.as_secs_f64() * 1e3,
        start.elapsed().as_secs_f64() * 1e3
    );
    assert!(read < 16 << 10, "a warm run reads a few kilobytes, not {read}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A level, or the SDKs an API is in, as `tools/lint/ApiDump.java` writes lint's.
fn shown_levels(since: ApiVersion, sdks: Option<&str>) -> String {
    let Some(sdks) = sdks else { return format!("0:{}.{}", since.major(), since.minor()) };
    let mut parts: Vec<String> = sdks
        .split(',')
        .map(|part| {
            let (sdk, version) = part.split_once(':').unwrap_or(("0", part));
            let v = ApiVersion::parse(version).unwrap_or(ApiVersion(0));
            format!("{sdk}:{}.{}", v.major(), v.minor())
        })
        .collect();
    parts.sort();
    parts.join(",")
}

/// Every answer of lint's own `ApiLookup` (written by `tools/lint/apidump.sh`) against this
/// reader's. `GREENLIGHT_TEST_API_XML` names the `api-versions.xml`, `GREENLIGHT_TEST_API_DUMP`
/// lint's answers for it.
#[test]
fn api_database_agrees_with_lint() {
    let (Some(xml), Some(dump)) = (std::env::var_os("GREENLIGHT_TEST_API_XML"), std::env::var_os("GREENLIGHT_TEST_API_DUMP")) else { return };
    let Ok(dump) = std::fs::read_to_string(&dump) else { return };
    let db = ApiDb::new(Path::new(&xml), None);
    assert!(db.available());
    let level = |v: Option<ApiVersion>| v.map_or("-".to_string(), |v| shown_levels(v, None));
    let (mut asked, mut differ) = (0, 0);
    for line in dump.lines() {
        let mut fields = line.split('\t');
        let (Some(question), Some(since), Some(deprecated), Some(removed)) = (fields.next(), fields.next(), fields.next(), fields.next()) else { continue };
        let words: Vec<&str> = question.split(' ').collect();
        let info = match words[..] {
            ["C", class] => db.class(class),
            ["M", class, name, desc] => db.method(class, name, desc),
            ["F", class, name] => db.field(class, name),
            ["X", from, to] => db.valid_cast(from, to),
            _ => panic!("not a question: {question}"),
        };
        let ours = match &info {
            Some(i) => (shown_levels(i.since, i.sdks.as_deref()), level(i.deprecated), level(i.removed)),
            None => ("-".to_string(), "-".to_string(), "-".to_string()),
        };
        asked += 1;
        if (ours.0.as_str(), ours.1.as_str(), ours.2.as_str()) != (since, deprecated, removed) {
            differ += 1;
            if differ <= 20 {
                println!("{question}: lint {since} {deprecated} {removed}, here {} {} {}", ours.0, ours.1, ours.2);
            }
        }
    }
    println!("api database against lint's ApiLookup: {asked} answers, {differ} differ");
    assert!(asked > 0);
    assert_eq!(differ, 0);
}
