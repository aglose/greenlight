package test.ctx

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsi(e: PsiElement) {}

class H(val c: UClass, val cn: UClass?, val cs: Array<UClass>, val l: List<UClass>)

fun inits(h: H) {
    val a: PsiElement = (h.c)
    val b: PsiElement = h.cs[0]
    val d: PsiElement = h.l[0]
    val e: PsiElement = (h.cn)!!
    val f: PsiElement = h.cn!!
    val g: PsiElement? = h.cn
    val i: PsiElement = h.l.first()
}

class Props(val h: H) {
    val p1: PsiElement = h.cn!!
    val p2: PsiElement get() = h.cn!!
    val p3: PsiElement
        get() {
            return h.cn!!
        }
    val p4: PsiElement = h.cs[0]
    fun f1(x: PsiElement = h.cn!!) {}
    fun f2(): PsiElement = h.cs[0]
    fun f3(): PsiElement = h.l[0]
    fun f4(): PsiElement? = h.cn
    fun f5(): PsiElement = (h.c)
}

fun lambdas(h: H) {
    val r: () -> PsiElement = { h.cn!! }
    val s = listOf(h).map<H, PsiElement> { it.cn!! }
}
