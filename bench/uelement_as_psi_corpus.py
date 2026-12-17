#!/usr/bin/env python3
"""Deterministic corpora for benchmarking lint's `UElementAsPsi` (python3 stdlib only).

    bench/uelement_as_psi_corpus.py OUT_PREFIX

writes four Gradle projects beside each other:

  OUT_PREFIX-app          an Android app: 100 modules (1 application, 99 libraries), 2,000 .kt
                          files under src/main/kotlin. Run it on the Android classpath (no UAST).
  OUT_PREFIX-app-lint     the same app plus one tiny `com.android.lint` module (`lint-checks`, 2
                          files). Run it with UAST, the IntelliJ core and lint's API on the classpath too.
  OUT_PREFIX-checks       a lint-checks module alone: 80 main .kt files of detectors that use UAST
                          and PSI. Run it on the lint + UAST + kotlinc classpath.
  OUT_PREFIX-checks-tests the same plus 80 files under src/test/kotlin.

The same arguments always write the same bytes (a seeded `random.Random`, no clock, no hashing of
unordered containers). Existing output directories are replaced.
"""

import os
import random
import shutil
import sys

APP_MODULES = 100
APP_FILES = 2000
CHECK_FILES = 80
TEST_FILES = 80


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def module_names():
    names = ["app"]
    for i in range(1, APP_MODULES):
        names.append("feature/f%02d" % i if i % 2 else "core/c%02d" % i)
    return names


def android_script(app):
    plugin = "com.android.application" if app else "com.android.library"
    return (
        "plugins {\n"
        '    id("%s")\n'
        '    kotlin("android")\n'
        "}\n\n"
        "android {\n"
        '    namespace = "com.example.mod"\n'
        "    compileSdk = 35\n"
        "    defaultConfig {\n"
        "        minSdk = 24\n"
        "    }\n"
        "}\n" % plugin
    )


def android_file(rng, pkg, idx):
    """One Android source file, dense in calls, properties, functions and returns."""
    cls = "Screen%04d" % idx
    other = "Repo%04d" % idx
    n = rng.randint(3, 7)
    lines = [
        "package %s" % pkg,
        "",
        "import android.content.Context",
        "import android.os.Bundle",
        "import android.util.Log",
        "import android.view.View",
        "import android.widget.TextView",
        "import androidx.appcompat.app.AppCompatActivity",
        "import androidx.lifecycle.LiveData",
        "import androidx.lifecycle.MutableLiveData",
        "import androidx.lifecycle.ViewModel",
        "",
        "data class Item%04d(val id: Long, val title: String, val tags: List<String> = emptyList())" % idx,
        "",
        "class %s(private val context: Context) {" % other,
        "    private val cache = mutableMapOf<Long, Item%04d>()" % idx,
        "    var lastError: String? = null",
        "",
        "    fun load(id: Long): Item%04d? {" % idx,
        "        val hit = cache[id]",
        "        if (hit != null) return hit",
        '        val name = context.getString(android.R.string.ok) + id.toString()',
        "        val item = Item%04d(id, name.trim(), listOf(name, name.lowercase()))" % idx,
        "        cache[id] = item",
        "        return item",
        "    }",
        "",
        "    fun all(): List<Item%04d> = cache.values.sortedBy { it.id }.filter { it.title.isNotEmpty() }" % idx,
        "}",
        "",
        "class %sViewModel(private val repo: %s) : ViewModel() {" % (cls, other),
        "    private val state = MutableLiveData<List<Item%04d>>()" % idx,
        "    val items: LiveData<List<Item%04d>> = state" % idx,
        "",
    ]
    for k in range(n):
        lines += [
            "    fun refresh%d(ids: List<Long>): Int {" % k,
            "        val loaded = ids.mapNotNull { repo.load(it) }",
            "        state.value = loaded.take(%d)" % rng.randint(1, 20),
            "        val count = loaded.count { it.tags.size > %d }" % rng.randint(0, 3),
            '        Log.d("%s", "refresh%d ${loaded.size} $count")' % (cls, k),
            "        return count + repo.all().size",
            "    }",
            "",
        ]
    lines += [
        "}",
        "",
        "class %sActivity : AppCompatActivity() {" % cls,
        "    private lateinit var title: TextView",
        "    private val repo by lazy { %s(this) }" % other,
        "",
        "    override fun onCreate(savedInstanceState: Bundle?) {",
        "        super.onCreate(savedInstanceState)",
        "        title = TextView(this)",
        "        setContentView(title)",
        "        val model = %sViewModel(repo)" % cls,
        "        val n = model.refresh0(listOf(1L, 2L, %dL))" % rng.randint(3, 99),
        '        title.text = getString(android.R.string.cancel) + " " + n',
        "        title.visibility = if (n > 0) View.VISIBLE else View.GONE",
        "        title.setOnClickListener { v -> onTap(v, n) }",
        "    }",
        "",
        "    private fun onTap(v: View, n: Int): Boolean {",
        "        val ok = v.isShown && n %% %d == 0" % rng.randint(2, 9),
        "        if (!ok) return false",
        "        v.alpha = 0.5f",
        "        return v.performClick()",
        "    }",
        "}",
        "",
    ]
    return "\n".join(lines)


def check_file(rng, pkg, idx, test):
    """A detector that uses UAST and PSI: some UElementAsPsi findings, many non-findings."""
    cls = ("Check%04dTest" if test else "Check%04dDetector") % idx
    # The helpers' names: a test file's own, not overloads of the main file's.
    tag = ("T%04d" if test else "%04d") % idx
    lines = [
        "package %s" % pkg,
        "",
        "import com.android.tools.lint.detector.api.Detector",
        "import com.android.tools.lint.detector.api.JavaContext",
        "import com.android.tools.lint.detector.api.SourceCodeScanner",
        "import com.intellij.psi.PsiClass",
        "import com.intellij.psi.PsiElement",
        "import com.intellij.psi.PsiMethod",
        "import com.intellij.psi.util.PsiTreeUtil",
        "import org.jetbrains.uast.UCallExpression",
        "import org.jetbrains.uast.UClass",
        "import org.jetbrains.uast.UElement",
        "import org.jetbrains.uast.UMethod",
        "",
        "fun takesPsi%s(e: PsiElement): Int = e.textLength" % tag,
        "fun takesClass%s(c: PsiClass?): String? = c?.qualifiedName" % tag,
        "fun PsiElement.ext%s(): Boolean = isValid" % tag,
        "",
        "class %s : Detector(), SourceCodeScanner {" % cls,
        '    override fun getApplicableMethodNames(): List<String> = listOf("foo%d", "bar%d")' % (idx, idx),
        "",
        "    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {",
        "        val receiver = node.receiver",
        "        val name = method.name",
        "        if (name.isEmpty()) return",
        "        val owner: PsiClass? = method.containingClass",
        "        takesClass%s(owner)" % tag,
        "        val parent = node.uastParent",
        "        report(context, node, parent)",
        "    }",
        "",
        "    private fun report(context: JavaContext, node: UElement, parent: UElement?): Boolean {",
        "        val psi: PsiElement? = node.sourcePsi",
        "        val ok = psi != null && parent != null",
        "        return ok && context.isEnabled(com.android.tools.lint.detector.api.Issue.create(\"\", \"\", \"\", com.android.tools.lint.detector.api.Category.CORRECTNESS, 1, com.android.tools.lint.detector.api.Severity.WARNING, com.android.tools.lint.detector.api.Implementation(javaClass, com.android.tools.lint.detector.api.Scope.JAVA_FILE_SCOPE)))",
        "    }",
        "",
    ]
    for k in range(rng.randint(3, 6)):
        kind = rng.randint(0, 5)
        lines.append("    fun case%d(c: UClass, m: UMethod, e: UElement): Any? {" % k)
        if kind == 0:
            lines += [
                "        takesPsi%s(m)" % tag,
                "        val n = takesPsi%s(c.javaPsi)" % tag,
                "        return n",
            ]
        elif kind == 1:
            lines += [
                "        val p = e as PsiElement",
                "        val q = e.sourcePsi ?: return null",
                "        return p.textLength + q.textLength",
            ]
        elif kind == 2:
            lines += [
                "        val owner: PsiElement = m",
                "        val f = c.containingFile",
                "        return owner.text + f.name",
            ]
        elif kind == 3:
            lines += [
                "        val all = c.methods.filter { it.name.startsWith(\"get\") }",
                "        val parent = PsiTreeUtil.getParentOfType(m.sourcePsi, PsiClass::class.java)",
                "        return all.size + (parent?.methods?.size ?: 0)",
            ]
        elif kind == 4:
            lines += [
                "        m.ext%s()" % tag,
                "        val ok = m.sourcePsi?.ext%s() == true" % tag,
                "        return if (ok) m.returnType else null",
            ]
        else:
            lines += [
                "        if (e is PsiElement) return e.text",
                "        val name = c.qualifiedName ?: c.name ?: return null",
                "        return name.length + m.parameterList.parametersCount",
            ]
        lines += ["    }", ""]
    lines += ["}", ""]
    return "\n".join(lines)


def write_app(root, rng, with_lint):
    names = module_names()
    include = list(names) + (["lint-checks"] if with_lint else [])
    write(os.path.join(root, "settings.gradle.kts"), 'rootProject.name = "bench-app"\n' + "".join('include(":%s")\n' % n.replace("/", ":") for n in include))
    write(os.path.join(root, "build.gradle.kts"), 'plugins {\n    id("com.android.application") version "8.7.0" apply false\n}\n')
    per = APP_FILES // len(names)
    idx = 0
    for mi, name in enumerate(names):
        write(os.path.join(root, name, "build.gradle.kts"), android_script(mi == 0))
        pkg = "com.example.%s" % name.replace("/", ".")
        for _ in range(per):
            idx += 1
            write(os.path.join(root, name, "src/main/kotlin", pkg.replace(".", "/"), "Screen%04d.kt" % idx), android_file(rng, pkg, idx))
    if with_lint:
        write(os.path.join(root, "lint-checks/build.gradle.kts"), 'plugins {\n    kotlin("jvm")\n    id("com.android.lint")\n}\n')
        for i in range(2):
            write(os.path.join(root, "lint-checks/src/main/kotlin/com/example/lint/Check%04dDetector.kt" % i), check_file(rng, "com.example.lint", i, False))


def write_checks(root, rng, tests):
    write(os.path.join(root, "settings.gradle.kts"), 'rootProject.name = "bench-checks"\ninclude(":checks")\n')
    write(os.path.join(root, "build.gradle.kts"), 'plugins {\n    kotlin("jvm") version "2.1.20" apply false\n}\n')
    write(os.path.join(root, "checks/build.gradle.kts"), 'plugins {\n    kotlin("jvm")\n    id("com.android.lint")\n}\n')
    for i in range(CHECK_FILES):
        write(os.path.join(root, "checks/src/main/kotlin/com/example/checks/Check%04dDetector.kt" % i), check_file(rng, "com.example.checks", i, False))
    if tests:
        for i in range(TEST_FILES):
            write(os.path.join(root, "checks/src/test/kotlin/com/example/checks/Check%04dTest.kt" % i), check_file(rng, "com.example.checks", i, True))


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: uelement_as_psi_corpus.py OUT_PREFIX")
    prefix = sys.argv[1].rstrip("/")
    for suffix, make in [
        ("-app", lambda d: write_app(d, random.Random(244), False)),
        ("-app-lint", lambda d: write_app(d, random.Random(244), True)),
        ("-checks", lambda d: write_checks(d, random.Random(4400), False)),
        ("-checks-tests", lambda d: write_checks(d, random.Random(4400), True)),
    ]:
        out = prefix + suffix
        if os.path.isdir(out):
            shutil.rmtree(out)
        make(out)
        print(out)


if __name__ == "__main__":
    main()
