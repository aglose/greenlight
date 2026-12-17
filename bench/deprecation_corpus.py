#!/usr/bin/env python3
"""Deterministic corpora for benchmarking detekt `Deprecation` (and the sem pass around it).

    python3 bench/deprecation_corpus.py OUT_DIR [--android-jar PATH]

Writes, under OUT_DIR:

  dep-synth/   a 40-module project of 4,001 files (3,960 Kotlin sources, 40 module build
               scripts, settings.gradle.kts). Module m00 is a `core` API: plain, overloaded,
               deprecated and constant-message-deprecated functions, deprecated classes and
               constructors, typealiases (one deprecated), `const val`s. Every other module has
               its own small API and files that call into it, into `core`, into android.jar
               (android-35), kotlin-stdlib, java.base and kotlinx-coroutines. A quarter of the
               files use deprecated APIs; one in twenty carries @file:Suppress("DEPRECATION").
  dep-types/   1,000 files that name 400 distinct library classes in type positions (imported,
               qualified, nullable, as type arguments). The classes are read from android.jar's
               entry list (sorted, so the pick depends only on that jar); without it a fixed list
               of java.* classes is cycled.

Nothing is random: the same arguments write the same bytes. Only the standard library is used.
"""

import os
import sys
import zipfile

MODULES = 40
FILES_PER_MODULE = 99  # Kotlin files per module, its API included: 40 * 99 = 3,960 in all
CORE_API = 30


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


# ---- dep-synth ---------------------------------------------------------------------------------

def core_api(i):
    return f"""package com.example.core

const val MSG_{i} = "use newTop{i}"
const val MSG2_{i} = MSG_{i} + " instead"

open class Service{i}(val id: Int) {{
    @Deprecated("old ctor {i}")
    constructor(name: String) : this(name.length)

    fun run(x: Int): Int = x + {i}
    fun run(x: String): String = x
    fun run(x: Int, y: Int): Int = x + y

    @Deprecated("use run(Int) {i}")
    fun oldRun(x: Int): Int = run(x)

    @Deprecated(MSG2_{i})
    fun constRun(x: Int): Int = x

    @Deprecated("gone", level = DeprecationLevel.ERROR)
    fun errRun(): Int = 0

    fun <T> generic(x: T): List<T> = listOf(x)

    companion object {{
        fun create(): Service{i} = Service{i}({i})
        @Deprecated("use create")
        fun make(): Service{i} = Service{i}({i})
    }}
}}

@Deprecated("old service {i}")
class OldService{i}(val v: Int) {{
    fun go(): Int = v
}}

data class Point{i}(val x: Int, val y: Int)

interface Repo{i}<T> {{
    fun load(id: Int): T?
    fun save(item: T)
}}

typealias ServiceAlias{i} = Service{i}

@Deprecated("alias gone {i}")
typealias OldAlias{i} = Service{i}

@Deprecated(MSG_{i})
fun oldTop{i}(x: Int): Int = x

fun newTop{i}(x: Int): Int = x
fun newTop{i}(x: String): String = x
fun Int.ext{i}(): Int = this + {i}
"""


def module_api(m):
    return f"""package com.example.m{m:02d}

@Deprecated("local old {m}")
fun localOld(x: Int): Int = x

fun localNew(x: Int): Int = x
fun localNew(x: Int, y: Int): Int = x + y

open class Local{m:02d}(val s: Any) {{
    @Deprecated("local member {m}")
    fun oldMember(): Int = s.hashCode()
    fun member(): Int = s.hashCode()
}}

class Box<T>(val value: T) {{
    fun get(): T = value
    fun <R> map(f: (T) -> R): Box<R> = Box(f(value))
}}
"""


def user_file(m, k):
    n = m * 1000 + k
    a = (n * 7) % CORE_API
    b = (n * 11 + 3) % CORE_API
    c = (n * 13 + 5) % CORE_API
    deprecated = n % 4 == 0
    suppressed = n % 20 == 1
    lines = []
    if suppressed:
        lines.append('@file:Suppress("DEPRECATION")')
        lines.append("")
    lines.append(f"package com.example.m{m:02d}")
    lines.append("")
    imports = [
        "android.app.Activity",
        "android.content.Context",
        "android.graphics.Rect",
        "android.os.Bundle",
        "android.os.Handler",
        "android.os.Looper",
        "android.text.Html",
        "android.view.View",
        "android.widget.TextView",
        f"com.example.core.Service{a}",
        f"com.example.core.Service{b}",
        f"com.example.core.ServiceAlias{c}",
        f"com.example.core.Point{a}",
        f"com.example.core.Repo{b}",
        f"com.example.core.newTop{a}",
        f"com.example.core.ext{c}",
        "java.util.Date",
        "java.util.concurrent.ConcurrentHashMap",
        "kotlinx.coroutines.Dispatchers",
        "kotlinx.coroutines.async",
        "kotlinx.coroutines.coroutineScope",
        "kotlinx.coroutines.delay",
        "kotlinx.coroutines.flow.Flow",
        "kotlinx.coroutines.flow.flow",
        "kotlinx.coroutines.flow.map",
        "kotlinx.coroutines.launch",
        "kotlinx.coroutines.runBlocking",
        "kotlinx.coroutines.withContext",
    ]
    if deprecated:
        imports += [
            f"com.example.core.OldService{b}",
            f"com.example.core.OldAlias{c}",
            f"com.example.core.oldTop{a}",
            "android.app.ProgressDialog",
            "android.preference.PreferenceManager",
        ]
    if n % 9 == 0:
        imports.append("com.example.core.*")
    for i in sorted(set(imports)):
        lines.append(f"import {i}")
    lines.append("")
    cls = f"Screen{k:03d}"
    lines.append(f"class {cls}(private val ctx: Context, private val service: Service{a}) : Local{m:02d}(Service{a}({k})) {{")
    lines.append(f"    private val cache: MutableMap<String, List<Point{a}>> = mutableMapOf()")
    lines.append("    private val views: ArrayList<View> = ArrayList()")
    lines.append(f"    private var repo: Repo{b}<Point{a}>? = null")
    lines.append("    private val counts = ConcurrentHashMap<String, Int>()")
    lines.append(f"    private val alias: ServiceAlias{c} = ServiceAlias{c}({k})")
    lines.append("")
    lines.append("    fun compute(xs: List<Int>, label: String?): Int {")
    lines.append(f"        val s2 = Service{b}(xs.size)")
    lines.append("        var total = 0")
    lines.append("        for (x in xs) {")
    lines.append("            total += service.run(x)")
    lines.append("            total += s2.run(x, total)")
    lines.append(f"            total += newTop{a}(x)")
    lines.append(f"            total += x.ext{c}()")
    lines.append("            total += localNew(x) + localNew(x, 1)")
    lines.append("        }")
    lines.append("        val names = xs.map { it.toString() }.filter { it.isNotEmpty() }.joinToString(\",\")")
    lines.append(f"        val p = Point{a}(total, names.length)")
    lines.append("        cache.getOrPut(label ?: \"\") { listOf(p) }")
    lines.append("        counts[names] = (counts[names] ?: 0) + 1")
    lines.append("        val text = label?.let { service.run(it) } ?: newTop%d(\"x\")" % a)
    lines.append("        val boxed = Box(total).map { it * 2 }.get()")
    lines.append("        val sum = xs.sumOf { it * 2 } + boxed + text.length + alias.run(1)")
    lines.append("        repeat(3) { total += it }")
    lines.append("        return buildString { append(sum); append(total) }.length + member()")
    lines.append("    }")
    lines.append("")
    lines.append("    fun ui(activity: Activity, view: View, tv: TextView, savedInstanceState: Bundle?) {")
    lines.append("        val r = Rect()")
    lines.append("        view.getGlobalVisibleRect(r)")
    lines.append("        tv.text = \"%d\".format(r.width())")
    lines.append("        views.add(view)")
    lines.append("        val h = Handler(Looper.getMainLooper())")
    lines.append("        h.post { tv.visibility = View.VISIBLE }")
    lines.append("        activity.runOnUiThread { view.invalidate() }")
    lines.append("        val d = Date(0L)")
    lines.append("        val t = d.time + ctx.hashCode()")
    lines.append("        tv.setText(t.toString())")
    lines.append("    }")
    lines.append("")
    lines.append("    suspend fun load(ids: List<Int>): List<Int> = coroutineScope {")
    lines.append("        val parts = ids.map { id -> async(Dispatchers.Default) { service.run(id) } }")
    lines.append("        withContext(Dispatchers.IO) { delay(1) }")
    lines.append("        parts.map { it.await() }")
    lines.append("    }")
    lines.append("")
    lines.append("    fun stream(): Flow<Int> = flow { emit(1); emit(service.run(2)) }.map { it + 1 }")
    lines.append("")
    lines.append("    fun blocking() = runBlocking { launch { delay(1) }; service.generic(1).size }")
    if deprecated:
        lines.append("")
        lines.append(f"    fun legacy(view: View, tv: TextView, old: OldService{b}, alias: OldAlias{c}): Int {{")
        lines.append(f"        val o = OldService{b}(3)")
        lines.append(f"        val s3 = Service{a}(\"name\")")
        lines.append("        var x = service.oldRun(1) + service.constRun(2) + o.go() + s3.id + old.go() + alias.id")
        lines.append(f"        x += oldTop{a}(x)")
        lines.append("        x += localOld(x) + oldMember()")
        lines.append(f"        x += Service{a}.make().id")
        lines.append("        val h = Handler()")
        lines.append("        h.post { tv.text = Html.fromHtml(\"<b>x</b>\") }")
        lines.append("        val dlg: ProgressDialog? = null")
        lines.append("        val prefs = PreferenceManager.getDefaultSharedPreferences(view.context)")
        lines.append("        val d = Date(\"2020-01-01\")")
        lines.append("        x += d.getYear() + d.getMonth()")
        lines.append("        x += view.context.resources.getColor(android.R.color.black)")
        lines.append("        return x + (dlg?.hashCode() ?: 0) + prefs.hashCode()")
        lines.append("    }")
        if n % 8 == 0:
            lines.append("")
            lines.append('    @Suppress("DEPRECATION")')
            lines.append(f"    fun quiet(): Int = oldTop{a}(1) + OldService{b}(1).go() + Handler().hashCode()")
    lines.append("}")
    lines.append("")
    lines.append(f"fun top{k:03d}(xs: List<Service{a}>): Map<Int, List<Service{a}>> = xs.groupBy {{ it.run(1) % 3 }}")
    lines.append("")
    return "\n".join(lines)


def synth(out):
    root = os.path.join(out, "dep-synth")
    includes = []
    total = 0
    for m in range(MODULES):
        mod = f"mod{m:02d}"
        includes.append(f'include(":{mod}")')
        mdir = os.path.join(root, mod)
        write(os.path.join(mdir, "build.gradle.kts"), 'plugins {\n    id("org.jetbrains.kotlin.jvm")\n}\n')
        total += 1
        if m == 0:
            # The core API, then users of it in its own package (with the module API every
            # module has, in that package too).
            src = os.path.join(mdir, "src/main/kotlin/com/example/core")
            for i in range(CORE_API):
                write(os.path.join(src, f"Api{i:02d}.kt"), core_api(i))
                total += 1
            write(os.path.join(src, "LocalApi.kt"), module_api(0).replace("package com.example.m00", "package com.example.core", 1))
            total += 1
            for k in range(FILES_PER_MODULE - CORE_API - 1):
                write(os.path.join(src, f"CoreUse{k:03d}.kt"), user_file(m, k).replace("package com.example.m00", "package com.example.core", 1))
                total += 1
            continue
        src = os.path.join(mdir, f"src/main/kotlin/com/example/m{m:02d}")
        write(os.path.join(src, "Api.kt"), module_api(m))
        total += 1
        for k in range(FILES_PER_MODULE - 1):
            write(os.path.join(src, f"Screen{k:03d}.kt"), user_file(m, k))
            total += 1
    write(os.path.join(root, "settings.gradle.kts"), 'rootProject.name = "dep-synth"\n' + "\n".join(includes) + "\n")
    total += 1
    return total


# ---- dep-types ---------------------------------------------------------------------------------

FALLBACK = [
    "java.io.File", "java.io.InputStream", "java.io.OutputStream", "java.io.Reader", "java.io.Writer",
    "java.net.URL", "java.net.URI", "java.net.Socket", "java.nio.ByteBuffer", "java.nio.file.Path",
    "java.util.Date", "java.util.Locale", "java.util.UUID", "java.util.Random", "java.util.Observable",
    "java.util.concurrent.Executor", "java.util.concurrent.Future", "java.util.regex.Pattern",
    "java.math.BigDecimal", "java.math.BigInteger", "java.time.Instant", "java.time.Duration",
    "java.lang.Thread", "java.lang.Runnable", "java.lang.StringBuilder", "java.lang.Process",
]


def library_classes(jar, want=400):
    if not jar or not os.path.isfile(jar):
        return [FALLBACK[i % len(FALLBACK)] for i in range(want)]
    with zipfile.ZipFile(jar) as z:
        names = sorted(
            n[:-6].replace("/", ".")
            for n in z.namelist()
            if n.endswith(".class") and "$" not in n and not n.endswith("package-info.class")
            and n.startswith(("android/", "java/", "javax/"))
        )
    # Only public classes are wanted, without reading the class files: skip the obviously internal.
    names = [n for n in names if ".internal." not in n and not n.split(".")[-1][0].islower()]
    step = max(1, len(names) // want)
    picked = names[::step][:want]
    return picked


def types_file(i, classes):
    lines = [f"package com.example.types.t{i % 50:02d}", ""]
    mine = [classes[(i * 37 + j * 13) % len(classes)] for j in range(12)]
    imported = sorted(set(mine[:6]))
    # Two classes of the same simple name cannot both be imported.
    seen = set()
    for c in imported:
        s = c.split(".")[-1]
        if s in seen:
            continue
        seen.add(s)
        lines.append(f"import {c}")
    lines.append("")
    simple = lambda c: c.split(".")[-1] if c.split(".")[-1] in seen and f"import {c}" in lines else c
    lines.append(f"class Holder{i:04d} {{")
    for j, c in enumerate(mine):
        t = simple(c)
        lines.append(f"    var f{j}: {t}? = null")
        lines.append(f"    val l{j}: List<{t}> = emptyList()")
        lines.append(f"    val m{j}: Map<String, {t}?> = emptyMap()")
    for j, c in enumerate(mine):
        t = simple(c)
        u = simple(mine[(j + 1) % len(mine)])
        lines.append(f"    fun g{j}(a: {t}?, b: List<{u}>, c: kotlin.collections.Map<{t}, {u}>?): {u}? = b.firstOrNull()")
        lines.append(f"    fun h{j}(xs: Array<{t}>, fn: ({t}) -> {u}?): Pair<{t}, {u}?>? = xs.firstOrNull()?.let {{ it to fn(it) }}")
    lines.append("}")
    lines.append("")
    for j, c in enumerate(mine[6:]):
        lines.append(f"fun top{i:04d}x{j}(x: {c}?, y: {c}?): {c}? = x ?: y")
    lines.append("")
    return "\n".join(lines)


def types(out, jar):
    root = os.path.join(out, "dep-types")
    classes = library_classes(jar)
    for i in range(1000):
        write(os.path.join(root, f"src/main/kotlin/com/example/types/t{i % 50:02d}/Types{i:04d}.kt"), types_file(i, classes))
    return len(set(classes))


def main():
    args = sys.argv[1:]
    jar = None
    if "--android-jar" in args:
        i = args.index("--android-jar")
        jar = args[i + 1]
        del args[i : i + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    out = args[0]
    n = synth(out)
    c = types(out, jar)
    print(f"dep-synth: {n} files; dep-types: 1000 files, {c} distinct library classes")


if __name__ == "__main__":
    main()
