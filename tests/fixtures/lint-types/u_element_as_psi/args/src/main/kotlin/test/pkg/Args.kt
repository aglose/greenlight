package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiMethod
import com.intellij.psi.util.PsiTreeUtil
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod
import org.jetbrains.uast.UVariable
import org.jetbrains.uast.getContainingUClass

fun takesPsi(e: PsiElement) {}
fun takesPsiN(e: PsiElement?) {}
fun takesClass(c: PsiClass) {}
fun takesPsiArr(e: Array<out PsiElement>) {}
fun takesPsiArrInv(e: Array<PsiElement>) {}
fun <T : PsiElement> takesGen(e: T) {}
fun takesVar(vararg e: PsiElement) {}
fun takesVarAfter(first: PsiElement, vararg rest: PsiElement) {}
fun takesTwo(a: PsiElement, b: PsiElement) {}
fun takesDefault(a: Int = 0, b: PsiElement? = null) {}
fun takesU(e: UElement) {}
fun takesAny(e: Any) {}
fun PsiElement.extWithParam(other: PsiElement) {}

fun overloaded(e: PsiElement) {}
fun overloaded(e: String) {}

class P(val e: PsiElement)
class Holder(val cls: UClass?) {
    fun method(): UMethod? = null
}
class Box<T>(val t: T)
open class Base(e: PsiElement)
class Derived(c: UClass) : Base(c)

class Args {
    fun member(e: PsiElement) {}

    fun plain(c: UClass, m: UMethod, v: UVariable, ms: Array<UMethod>) {
        takesPsi(c)
        takesPsiN(c)
        takesClass(c)
        takesPsi(m)
        takesPsi(v)
        takesPsiArr(ms)
        takesU(c)
        takesAny(c)
        member(m)
        this.member(m)
        overloaded(c)
    }

    fun generic(c: UClass) {
        takesGen(c)
        Box<PsiElement>(c)
        Box(c)
    }

    fun varargs(c: UClass, m: UMethod) {
        takesVar(c)
        takesVar(c, m)
        takesVarAfter(c, m)
    }

    fun named(c: UClass, m: UMethod) {
        takesTwo(a = c, b = m)
        takesTwo(b = c, a = m)
        takesDefault(b = c)
        takesTwo(c, b = m)
    }

    fun constructors(c: UClass) {
        P(c)
        val p = P(e = c)
    }

    fun javaMethods(m: UMethod, c: UClass) {
        PsiTreeUtil.getParentOfType(m, PsiClass::class.java)
        PsiTreeUtil.getParentOfType(m, PsiClass::class.java, true)
        PsiTreeUtil.isAncestor(c, m, true)
        PsiTreeUtil.findChildOfType(c, PsiMethod::class.java)
        c.isInheritor(c, true)
        c.extWithParam(c)
    }

    fun functionTypes(c: UClass, f: (PsiElement) -> Unit) {
        f(c)
        f.invoke(c)
    }

    fun shapes(c: UClass?, m: UMethod, h: Holder, hn: Holder?) {
        takesPsi(c!!)
        takesPsi((m))
        takesPsi(m as UClass)
        takesPsiN(h.cls)
        takesPsiN(hn?.cls)
        takesPsiN(h.method())
        takesPsiN(m.getContainingUClass())
        takesPsi(if (m.isConstructor) m else c)
        takesPsiN(c ?: m)
        takesPsi(m.javaPsi)
        takesPsi(m.sourcePsi!!)
    }

    fun twice(c: UClass) {
        takesTwo(c, c)
    }
}
