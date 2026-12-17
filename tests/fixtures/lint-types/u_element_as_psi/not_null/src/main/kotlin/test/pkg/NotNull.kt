package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsi(e: PsiElement) {}
fun <T> id(t: T): T = t

class H(val c: UClass?)

fun notNull(c: UClass, cn: UClass?, h: H) {
    val a: PsiElement = cn!!
    takesPsi(cn!!)
    val b: PsiElement = c.takeIf { true }!!
    takesPsi(c.takeIf { true }!!)
    val d: PsiElement = (cn)!!
    val e: PsiElement = id(cn)!!
    val f: PsiElement = h.c!!
    takesPsi(h.c!!)
    val g = cn!!
    takesPsi(g)
    val i: PsiElement = cn as UClass
    val j = c.takeIf { true }!!
    takesPsi(j)
    val k: PsiElement = c.takeIf { true } as UClass
    val l: PsiElement = listOf(cn).first()!!
    var m: PsiElement? = null
    m = cn!!
    m = c.takeIf { true }!!
}

fun ret(cn: UClass?): PsiElement = cn!!
fun ret2(c: UClass): PsiElement = c.takeIf { true }!!
fun ret3(c: UClass): PsiElement {
    return c.takeIf { true }!!
}

class Holder(cn: UClass?) {
    var m: PsiElement? = null
    val q: PsiElement = (cn!!)
    val q2: PsiElement = cn!! as UClass

    fun set(cn: UClass?) {
        this.m = cn!!
        m = (cn!!)
        takesPsi((cn!!))
    }

    fun r(cn: UClass?): PsiElement {
        return (cn!!)
    }

    fun r2(cn: UClass?): PsiElement = (cn)!! as UClass
}
