#!/usr/bin/env python3
"""bench/mec_corpus.py OUT_DIR -- deterministic corpora for timing MemberExtensionConflict.

Writes, under OUT_DIR (created; each corpus directory is replaced):

  mec-noext/    2,000 files in 100 packages, no extension function anywhere, ~54 imports a
                file, and ~60 qualified calls a file of standard-library names (map, let, apply,
                plus, append, filter, also, ...): every call is one the check must turn down.
  mec-ext/      2,000 files with 1,560 extension functions: extensions named like members of
                the project's classes (conflicts, reported), extensions of String/List with
                their own names, and extensions named like standard-library functions, used
                through explicit imports, star imports and the file's own package.
  mec-diamond/  a depth-14 diamond of interfaces (two at each level, each extending both of the
                level below) under a class, a member with a body at the root, an extension of
                the class imported by name, and 100 calls of it.
  mec-edge/     a few files for exactness rather than time: aliased imports, a star import of an
                object, an unknown star import, extensions of kotlin.* imported by name,
                backquoted names, the empty package, a package under kotlin.
  mec-edge-javalang/  the same, with the project declaring extensions in java.lang.

Each corpus has a lint.xml turning MemberExtensionConflict on and an AndroidManifest.xml. Pure
python3 standard library, no randomness: the same bytes on every run.

Timing (the classpath names android.jar and kotlin-stdlib; see tools/ci/lint-classpath.sh):

  greenlight check OUT_DIR/mec-noext --classpath CP --lint-config OUT_DIR/mec-noext/lint.xml \
      --no-baseline --exit-zero --stats [--only MemberExtensionConflict]
"""
import os
import shutil
import sys

LINT_XML = """<?xml version="1.0" encoding="UTF-8"?>
<lint>
    <issue id="MemberExtensionConflict" severity="warning" />
</lint>
"""

MANIFEST = """<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.bench"><application/></manifest>
"""

# Classes android.jar and kotlin-stdlib have: explicit imports that resolve.
LIB_IMPORTS = [
    "android.app.Activity", "android.app.Application", "android.app.Service", "android.content.Context",
    "android.content.Intent", "android.content.SharedPreferences", "android.graphics.Bitmap",
    "android.graphics.Canvas", "android.graphics.Color", "android.graphics.Paint", "android.graphics.Rect",
    "android.net.Uri", "android.os.Build", "android.os.Bundle", "android.os.Handler", "android.os.Looper",
    "android.text.TextUtils", "android.util.Log", "android.util.SparseArray", "android.view.LayoutInflater",
    "android.view.View", "android.view.ViewGroup", "android.widget.Button", "android.widget.FrameLayout",
    "android.widget.ImageView", "android.widget.LinearLayout", "android.widget.TextView", "java.io.File",
    "java.io.IOException", "java.util.ArrayList", "java.util.HashMap", "java.util.Locale",
    "java.util.concurrent.TimeUnit", "java.util.concurrent.atomic.AtomicInteger", "kotlin.math.max",
    "kotlin.math.min", "kotlin.math.abs", "kotlin.collections.ArrayDeque",
]

N_PKG = 100
PER_PKG = 20


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def fresh(out, name):
    d = os.path.join(out, name)
    if os.path.isdir(d):
        shutil.rmtree(d)
    os.makedirs(d)
    write(os.path.join(d, "lint.xml"), LINT_XML)
    write(os.path.join(d, "AndroidManifest.xml"), MANIFEST)
    return d


def cls_name(p, i):
    return f"C{p}x{i}"


def project_imports(p, i, count):
    out = []
    for k in range(count):
        q = (p + 1 + k * 7) % N_PKG
        j = (i + k * 3) % PER_PKG
        if q == p:
            q = (q + 1) % N_PKG
        out.append(f"com.bench.p{q}.{cls_name(q, j)}")
    return out


def stdlib_body(p, i):
    """~60 qualified calls of standard-library names, none of them an extension of the project."""
    lines = []
    for r in range(6):
        lines += [
            f"        val a{r} = items.map {{ it + {r} }}.filter {{ it > {r} }}",
            f"        val b{r} = name.let {{ it.length }}.plus({r})",
            f"        val c{r} = items.toMutableList().apply {{ add({r}) }}.also {{ it.size }}",
            f"        sb.append(name).append(a{r}.size).append(b{r})",
            f"        val d{r} = name.trim().lowercase().takeIf {{ it.isNotEmpty() }}",
            f"        val e{r} = c{r}.joinToString(\",\").plus(d{r}).substring(0)",
        ]
    return lines


def noext(out):
    d = fresh(out, "mec-noext")
    for p in range(N_PKG):
        for i in range(PER_PKG):
            c = cls_name(p, i)
            imps = LIB_IMPORTS + project_imports(p, i, 16)
            body = [f"package com.bench.p{p}", ""]
            body += [f"import {x}" for x in imps]
            body += [
                "",
                f"class {c}(val name: String, val items: List<Int>) {{",
                "    private val sb = StringBuilder()",
                "",
                "    fun render(v: View): String {",
            ]
            body += stdlib_body(p, i)
            body += [
                "        v.setOnClickListener { }",
                "        return sb.toString()",
                "    }",
                "",
                "    fun size(): Int = items.size",
                "}",
                "",
            ]
            write(os.path.join(d, "src", f"p{p}", f"{c}.kt"), "\n".join(body))


def ext(out):
    """1,560 extensions: in each package files 0..15 declare one each (1,600), less 4 in every tenth."""
    d = fresh(out, "mec-ext")
    n_ext = 0
    for p in range(N_PKG):
        for i in range(PER_PKG):
            c = cls_name(p, i)
            q = (p + 3) % N_PKG
            other = cls_name(q, i)
            imps = LIB_IMPORTS + project_imports(p, i, 12)
            star = f"com.bench.p{(p + 5) % N_PKG}.*"
            imps.append(f"com.bench.p{q}.{other}")
            body = [f"package com.bench.p{p}", ""]
            body += [f"import {x}" for x in imps]
            body.append(f"import {star}")
            has_ext = i < 16 and not (p % 10 == 0 and i >= 12)
            kind = i % 4
            if has_ext:
                n_ext += 1
            body += [
                "",
                f"class {c}(val name: String, val items: List<Int>) {{",
                "    private val sb = StringBuilder()",
                "",
                "    fun render(v: View): String {",
            ]
            body += stdlib_body(p, i)
            body += [
                f"        val o = {other}(name, items)",
                "        o.size()",
                "        o.render(v)",
                f"        name.shout{(i + 1) % 16}()",
                "        items.total()",
                "        v.setOnClickListener { }",
                "        return sb.toString()",
                "    }",
                "",
                "    fun size(): Int = items.size",
                "    fun append(x: Int): Int = x",
                "}",
                "",
            ]
            if has_ext:
                if kind == 0:
                    # Named like a member of the class of the package three up that this
                    # package's file `i` calls `size()` on: a conflict, by the same package.
                    body += [f"fun com.bench.p{q}.{other}.size(): Int = 0", ""]
                elif kind == 1:
                    body += [f"fun String.shout{i}(): String = uppercase()", ""]
                elif kind == 2:
                    body += [f"fun List<Int>.total{'' if i == 2 else i}(): Int = sum()", ""]
                else:
                    body += [f"fun {c}.append(x: Int, y: Int): Int = x + y", ""]
            write(os.path.join(d, "src", f"p{p}", f"{c}.kt"), "\n".join(body))
    assert n_ext == 1560, n_ext


def diamond(out):
    d = fresh(out, "mec-diamond")
    depth = 14
    lib = ["package d", "", "interface L0 {", "    fun foo() {}", "}"]
    for k in range(1, depth + 1):
        below = "L0" if k == 1 else f"L{k - 1}a, L{k - 1}b"
        lib += [f"interface L{k}a : {below}", f"interface L{k}b : {below}"]
    lib += [f"class Leaf : L{depth}a, L{depth}b", ""]
    write(os.path.join(d, "src", "d", "Lib.kt"), "\n".join(lib))
    use = ["package e", "", "import d.Leaf", "", "fun Leaf.foo() {}", "", "fun use(leaf: Leaf) {"]
    use += ["    leaf.foo()" for _ in range(100)]
    use += ["}", ""]
    write(os.path.join(d, "src", "e", "Use.kt"), "\n".join(use))


EDGE_LIB = """package lib

class Box(val n: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = listOf(n).iterator()
    fun size(): Int = n
    fun count(): Int = n
    fun plus(o: Box): Box = Box(n + o.n)
    fun append(x: Int): Int = x
    fun shout(): String = "a"
}

fun Box.size(): Int = 0
fun Box.shout(): String = "b"
fun Box.append(x: Int): Int = x + 1

object Exts {
    fun Box.plus(o: Box): Box = o
    fun Box.append(x: Int): Int = x
}
"""

# Files that take each of `scan_scopes`' paths: aliased imports, a star import of an object, an
# unknown star import, explicit imports of `kotlin.*` extensions, backquoted names, the empty
# package, a package of `kotlin.*`'s, extensions of the file's own package.
EDGE_FILES = {
    "alias/Use.kt": """package alias

import lib.Box
import lib.size as sz
import lib.shout
import kotlin.collections.count as cnt

fun use(b: Box) {
    b.size()
    b.sz()
    b.shout()
    b.count()
    b.cnt()
    b.append(1)
}
""",
    "objstar/Use.kt": """package objstar

import lib.Box
import lib.Exts.*

fun use(b: Box) {
    b.plus(b)
    b.append(2)
    b.size()
    listOf(1).map { it }
}
""",
    "unknown/Use.kt": """package unknown

import lib.Box
import lib.size
import does.not.exist.*

fun use(b: Box) {
    b.size()
    b.shout()
}
""",
    "kimport/Use.kt": """package kimport

import lib.Box
import lib.*
import kotlin.collections.count
import kotlin.collections.plus
import kotlin.text.append

fun use(b: Box, sb: StringBuilder) {
    b.count()
    b.plus(b)
    b.size()
    b.`size`()
    b.`shout`()
    sb.append("x")
    b.append(3)
}
""",
    "Root.kt": """import lib.Box
import lib.shout

fun Box.count(): Int = 1

fun use(b: Box) {
    b.count()
    b.shout()
    b.size()
}
""",
    "kotlin/custom/Use.kt": """package kotlin.custom

import lib.Box

fun Box.size(): Int = 2
fun Box.count(): Int = 2

fun use(b: Box) {
    b.size()
    b.count()
}
""",
    "kotlinx/custom/Use.kt": """package kotlinx.custom

import lib.Box
import kotlin.custom.*

fun Box.shout(): String = "c"

fun use(b: Box) {
    b.size()
    b.count()
    b.shout()
}
""",
    "own/Use.kt": """package own

import lib.Box

fun Box.size(): Int = 3
fun String.size(): Int = 3

fun use(b: Box, s: String) {
    b.size()
    s.size()
    s.length.plus(1)
}
""",
}


def edge(out):
    d = fresh(out, "mec-edge")
    write(os.path.join(d, "src", "lib", "Lib.kt"), EDGE_LIB)
    for path, text in EDGE_FILES.items():
        write(os.path.join(d, "src", path), text)
    # The project declares in a default import's package: `scan_scopes` reads each one.
    d = fresh(out, "mec-edge-javalang")
    write(os.path.join(d, "src", "lib", "Lib.kt"), EDGE_LIB)
    for path, text in EDGE_FILES.items():
        write(os.path.join(d, "src", path), text)
    write(os.path.join(d, "src", "java", "lang", "Ext.kt"), "package java.lang\n\nimport lib.Box\n\nfun Box.shout(): String = \"d\"\nfun Box.count(): Int = 4\n")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    noext(out)
    ext(out)
    diamond(out)
    edge(out)


if __name__ == "__main__":
    main()
