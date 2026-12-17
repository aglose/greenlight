#!/usr/bin/env python3
"""Deterministic Kotlin corpora for benchmarking lint's `Immutable` check (perf follow-up to #241).

    python3 bench/immutable_corpus.py OUT_DIR [CORPUS...]

writes OUT_DIR/immutable-<corpus>/ for each corpus named (default: all of them):

  zero2k  2,000 files, 6,009 classes and objects, none annotated @Immutable: classes extending
          project base classes and library classes (Activity, FrameLayout, AbstractList, ...),
          implementing library interfaces, data classes, objects, interfaces, enums.
  zero6k  The same shapes over 6,000 files.
  edge    Few files, for comparing findings rather than timing: superclass chains longer than
          64, cycles, a class declared in two source sets, the ways @Immutable is named.
  deep    500 files: 500 classes annotated @Immutable with 15 fields each, in 10 superclass
          chains 50 deep; beside each, a class of a 50-deep chain that is not annotated (field
          types whose chains are walked to the end), a subclass inheriting the annotation, a class
          implementing an @Immutable interface, and a view extending a library class.

Run with error_prone_annotations on the classpath (with android.jar and kotlin-stdlib), e.g.

    greenlight check OUT_DIR/immutable-deep --only Immutable --classpath LIST --stats

Pure python3 standard library; the same arguments always write the same bytes.
"""

import os
import shutil
import sys

LIB_BASES = [
    ("android.app.Activity", "()"),
    ("android.widget.FrameLayout", "(ctx)"),
    ("java.util.AbstractList<String>", "()"),
    ("android.content.BroadcastReceiver", "()"),
    ("android.view.View", "(ctx)"),
    ("java.lang.Thread", "()"),
]
LIB_IFACES = [
    "Runnable",
    "java.io.Serializable",
    "android.view.View.OnClickListener",
    "java.lang.AutoCloseable",
    "kotlin.collections.Iterator<String>",
]
FIELD_TYPES = [
    ("String", '""'),
    ("Int", "0"),
    ("List<String>", "emptyList()"),
    ("MutableList<String>", "mutableListOf()"),
    ("java.util.Date", "java.util.Date()"),
    ("android.graphics.Rect", "android.graphics.Rect()"),
    ("Long", "0L"),
    ("Map<String, Int>", "emptyMap()"),
    ("java.util.UUID", "java.util.UUID.randomUUID()"),
    ("IntArray", "IntArray(1)"),
    ("android.net.Uri?", "null"),
    ("kotlin.text.Regex", 'Regex("x")'),
    ("java.lang.StringBuilder", "StringBuilder()"),
    ("android.os.Bundle", "android.os.Bundle()"),
    ("Boolean", "false"),
]


def iface_body(iface):
    if iface == "Runnable":
        return "    override fun run() {}\n"
    if iface == "android.view.View.OnClickListener":
        return "    override fun onClick(v: android.view.View?) {}\n"
    if iface == "java.lang.AutoCloseable":
        return "    override fun close() {}\n"
    if iface.startswith("kotlin.collections.Iterator"):
        return '    override fun hasNext() = false\n    override fun next() = ""\n'
    return ""


def lib_body(base):
    if base.startswith("java.util.AbstractList"):
        return '    override val size: Int get() = 0\n    override fun get(index: Int) = ""\n'
    if base == "android.content.BroadcastReceiver":
        return "    override fun onReceive(c: android.content.Context?, i: android.content.Intent?) {}\n"
    return ""


def zero_class(pkg_idx, i, n):
    """One declaration of the corpora without @Immutable; `n` numbers it in the corpus."""
    kind = n % 9
    name = f"C{n}"
    ft, fv = FIELD_TYPES[n % len(FIELD_TYPES)]
    ft2, fv2 = FIELD_TYPES[(n * 7 + 3) % len(FIELD_TYPES)]
    if kind == 0:
        # A project chain: Base<k> extends Base<k-1>.
        return f"open class {name}(val a: {ft}, var b: Int = 0) : Base{n % 5}() {{\n    val c: {ft2} = {fv2}\n}}\n"
    if kind == 1:
        base, args = LIB_BASES[n % len(LIB_BASES)]
        ctor = "(ctx: android.content.Context)" if args == "(ctx)" else ""
        return f"class {name}{ctor} : {base}{args} {{\n    private var state: {ft} = {fv}\n{lib_body(base)}}}\n"
    if kind == 2:
        iface = LIB_IFACES[n % len(LIB_IFACES)]
        return f"class {name}(private val x: {ft}) : {iface} {{\n{iface_body(iface)}}}\n"
    if kind == 3:
        return f"data class {name}(val id: Long, val name: String, val tags: List<String>, var extra: {ft2})\n"
    if kind == 4:
        return f"object {name} {{\n    val cache: MutableMap<String, Int> = mutableMapOf()\n}}\n"
    if kind == 5:
        return f"interface {name} {{\n    fun f(): Int\n}}\n"
    if kind == 6:
        return f"enum class {name} {{ A, B }}\n"
    if kind == 7:
        iface = LIB_IFACES[(n + 1) % len(LIB_IFACES)]
        return f'@Suppress("unused")\nopen class {name} : Base{(n + 2) % 5}(), {iface} {{\n    var count = 0\n{iface_body(iface)}}}\n'
    return f"@Deprecated(\"x\")\nclass {name}<T>(val t: T, val list: ArrayList<T>) : Comparable<{name}<T>> {{\n    override fun compareTo(other: {name}<T>) = 0\n}}\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def manifest(root):
    write(
        os.path.join(root, "AndroidManifest.xml"),
        '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.bench">\n'
        '    <uses-sdk android:minSdkVersion="24" android:targetSdkVersion="35" />\n'
        "</manifest>\n",
    )


def zero(root, files):
    manifest(root)
    bases = "package com.bench.base\n\n" + "".join(
        f"open class Base{k}{'' if k == 0 else f' : Base{k - 1}()'} {{\n    val b{k}: String = \"\"\n}}\n" for k in range(5)
    )
    write(os.path.join(root, "src/main/java/com/bench/base/Bases.kt"), bases)
    n = 0
    for fi in range(files):
        mod = fi // 100
        pkg = f"com.bench.m{mod}"
        count = 12 if fi == 0 else 3
        body = [f"package {pkg}\n\nimport com.bench.base.*\n"]
        for i in range(count):
            body.append(zero_class(mod, i, n))
            n += 1
        write(os.path.join(root, f"src/main/java/com/bench/m{mod}/File{fi}.kt"), "\n".join(body))
    return n


def deep(root):
    manifest(root)
    chains, depth = 10, 50
    common = (
        "package com.bench.deep\n\n"
        "import com.google.errorprone.annotations.Immutable\n\n"
        "@Immutable\ninterface ImmIface\n\n"
        "interface Plain\n"
    )
    write(os.path.join(root, "src/main/java/com/bench/deep/Common.kt"), common)
    for k in range(chains * depth):
        c, d = divmod(k, depth)
        imm = f"Imm{c}_{d}"
        sup = f" : Imm{c}_{d - 1}()" if d else ""
        msup = f" : M{c}_{d - 1}()" if d else ""
        fields = []
        for j in range(15):
            sel = (k + j) % 20
            if sel < len(FIELD_TYPES):
                t, v = FIELD_TYPES[sel]
            elif sel == 15:
                t, v = f"M{c}_{depth - 1}", f"M{c}_{depth - 1}()"
            elif sel == 16:
                t, v = f"M{(c + 1) % chains}_{d}", f"M{(c + 1) % chains}_{d}()"
            elif sel == 17:
                t, v = f"Imm{c}_0", f"Imm{c}_0()"
            elif sel == 18:
                t, v = "ImmIface?", "null"
            else:
                t, v = "Plain?", "null"
            kw = "var" if j % 4 == 0 else "val"
            fields.append(f"    {kw} f{j}: {t} = {v}\n")
        text = (
            "package com.bench.deep\n\n"
            "import com.google.errorprone.annotations.Immutable\n\n"
            f"@Immutable\nopen class {imm}{sup} {{\n{''.join(fields)}}}\n\n"
            f"open class M{c}_{d}{msup} {{\n    val m{d}: Int = 0\n}}\n\n"
            f"class Sub{c}_{d}(val s: String, var t: java.util.Date) : {imm}()\n\n"
            f"class Impl{c}_{d} : Plain, Runnable, ImmIface {{\n    override fun run() {{}}\n}}\n\n"
            f"class View{c}_{d}(ctx: android.content.Context) : android.widget.FrameLayout(ctx), java.io.Serializable {{\n"
            f"    var label: String = \"\"\n}}\n"
        )
        write(os.path.join(root, f"src/main/java/com/bench/deep/c{c}/D{d}.kt"), text)


def edge(root):
    """Cases where a memo could go wrong: chains longer than the 64 hops lint's port walks (with
    the annotation at the far end, near the start, and nowhere), cycles, names the project
    declares twice (each file sees its own), and the ways the annotation is named."""
    manifest(root)
    src = os.path.join(root, "src/main/java/com/bench/edge")
    imp = "package com.bench.edge\n\nimport com.google.errorprone.annotations.Immutable\n\n"
    # Chains of 80: L (annotated at the root), N (annotated nowhere), H (annotated at hop 10).
    chain = [imp, "@Immutable\nopen class L0\nopen class N0\nopen class H0\n"]
    for d in range(1, 80):
        chain.append(f"open class L{d} : L{d - 1}()\nopen class N{d} : N{d - 1}()\n")
        chain.append(f"{'@Immutable ' if d == 10 else ''}open class H{d} : H{d - 1}()\n")
    chain.append("open class CycA : CycB()\nopen class CycB : CycA()\n")
    write(os.path.join(src, "Chains.kt"), "".join(chain))
    # Fields of chain types, from both ends and the middle, in several orders.
    orders = [list(range(0, 80, 7)), list(range(79, -1, -9)), [64, 65, 63, 0, 1, 15, 16, 14, 79, 50]]
    for i, order in enumerate(orders):
        for fam in "LNH":
            fields = "".join(f"    val {fam.lower()}{d}: {fam}{d} = {fam}{d}()\n" for d in order)
            body = f"@Immutable\nclass Holder{fam}{i} {{\n{fields}    val cyc: CycA? = null\n}}\n\n"
            subs = "".join(f"class Sub{fam}{i}_{d}(var x: Int) : {fam}{d}()\n" for d in order)
            write(os.path.join(src, f"Holder{fam}{i}.kt"), imp + body + subs)
    # Twice declared: com.bench.edge.dup.Twice, annotated in one source set only.
    write(os.path.join(root, "src/debug/java/com/bench/edge/dup/Twice.kt"), "package com.bench.edge.dup\n\nimport com.google.errorprone.annotations.Immutable\n\n@Immutable\nopen class Twice\n\nclass UseD(var t: Twice) : Twice()\n")
    write(os.path.join(root, "src/release/java/com/bench/edge/dup/Twice.kt"), "package com.bench.edge.dup\n\nopen class Twice(var w: Int)\n\nclass UseR(var t: Twice) : Twice(1)\n")
    for i in range(6):
        write(os.path.join(src, f"UsesTwice{i}.kt"), imp + "import com.bench.edge.dup.Twice\n\n" + f"@Immutable\nclass UsesTwice{i}(val t: Twice, val l: L{i * 13}) : Twice()\n")
    # How the annotation is named; known immutable types, lazy fields, type parameters.
    write(os.path.join(src, "Names.kt"), (
        "package com.bench.edge\n\n"
        "import com.google.errorprone.annotations.Immutable as Imm\n"
        "import com.google.errorprone.annotations.ImmutableTypeParameter\n"
        "import com.google.errorprone.annotations.concurrent.LazyInit\n\n"
        "typealias Frozen = com.google.errorprone.annotations.Immutable\n\n"
        "@Imm\nclass ByAlias(var a: Int, val p: Pair<Int, Int>, val u: Unit, val s: String)\n\n"
        "@Frozen\nclass ByTypealias<T, @ImmutableTypeParameter U>(val t: T, val u: U, val l: kotlin.text.Regex)\n\n"
        "@com.google.errorprone.annotations.Immutable\nclass ByFq {\n    @LazyInit var lazy: String = \"\"\n    @Suppress(\"x\") var plain: String = \"\"\n    val list: java.util.ArrayList<String> = java.util.ArrayList()\n}\n\n"
        "@Imm(containerOf = [\"T\"])\nclass Container<T>(val t: T)\n\n"
        "@Imm\ninterface ImmI\n\n"
        "class ImplI : ImmI, Runnable {\n    override fun run() {}\n}\n\n"
        "object Obj : ImmI\n\n"
        "@Imm\nabstract class WithView(val v: android.view.View, val d: java.util.Date, val b: android.os.Bundle)\n"
    ))


CORPORA = {
    "zero2k": lambda root: zero(root, 2000),
    "zero6k": lambda root: zero(root, 6000),
    "deep": deep,
    "edge": edge,
}


def main(argv):
    if len(argv) < 2:
        sys.exit(__doc__)
    out = argv[1]
    names = argv[2:] or list(CORPORA)
    for name in names:
        if name not in CORPORA:
            sys.exit(f"unknown corpus {name}: one of {', '.join(CORPORA)}")
        root = os.path.join(out, f"immutable-{name}")
        if os.path.isdir(root):
            shutil.rmtree(root)
        n = CORPORA[name](root)
        print(f"{root}" + (f": {n} declarations" if n else ""))


if __name__ == "__main__":
    main(sys.argv)
