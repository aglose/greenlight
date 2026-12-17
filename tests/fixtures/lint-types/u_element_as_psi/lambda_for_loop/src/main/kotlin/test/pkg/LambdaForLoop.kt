package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UMethod

fun takesPsi(e: PsiElement) {}

fun forEachIt(ns: List<UClass>) {
    ns.forEach { takesPsi(it) }
    ns.forEach { n -> takesPsi(n) }
    ns.forEachIndexed { i, n -> takesPsi(n) }
}

fun forLoop(ns: List<UClass>, arr: Array<UMethod>) {
    for (c in ns) takesPsi(c)
    for (m in arr) {
        takesPsi(m)
    }
}

fun calls(ns: List<UClass>, m: UMethod) {
    takesPsi(ns.first())
    takesPsi(ns[0])
    takesPsi(ns.single { it.isInterface })
    takesPsi(listOf(m).first())
}

fun inferredLocals(c: UClass, m: UMethod?) {
    val x = c
    takesPsi(x)
    val y = m ?: return
    takesPsi(y)
    m?.let { takesPsi(it) }
    m?.let { mm -> takesPsi(mm) }
    with(c) { takesPsi(this) }
    c.apply { takesPsi(this) }
}

fun lambdaResult(ns: List<UClass>): List<PsiElement> = ns.map { it }
