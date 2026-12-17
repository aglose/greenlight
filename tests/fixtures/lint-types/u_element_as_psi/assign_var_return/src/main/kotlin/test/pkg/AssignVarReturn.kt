package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiMethod
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod

val topLevelU: UClass = TODO()
val topLevelPsi: PsiElement = topLevelU
val topLevelInferred = topLevelU
var topLevelVar: PsiElement? = null

class Members(val u: UClass, m: UMethod) {
    val asPsi: PsiElement = u
    val fromParam: PsiMethod = m
    val inferred = u
    var mutable: PsiElement? = null
    val getter: PsiElement
        get() = u
    val getterBlock: PsiElement
        get() {
            return u
        }
    val lazyOne: PsiElement by lazy { u }

    fun assign(other: UClass) {
        mutable = other
        this.mutable = other
        topLevelVar = other
        var local: PsiElement? = null
        local = other
        local = other as PsiElement
        val array = arrayOfNulls<PsiElement>(1)
        array[0] = other
        var u2: UElement = other
        u2 = other
    }

    fun locals(c: UClass, m: UMethod) {
        val a: PsiClass = c
        val b: PsiElement = c
        val d: PsiElement? = m
        val e: PsiMethod = m
        val f: UElement = c
        val g: PsiElement = if (c.isInterface) c else m
        val h: PsiElement = c as PsiElement
        val i: Array<PsiElement> = arrayOf<UClass>(c) as Array<PsiElement>
        val (x, y) = Pair(c, m)
    }

    fun returnsPsi(m: UMethod): PsiElement {
        return m
    }

    fun returnsMethod(m: UMethod): PsiMethod = m

    fun returnsBlockMethod(m: UMethod): PsiMethod {
        if (m.isConstructor) return m
        return m.javaPsi
    }

    fun returnsU(m: UMethod): UElement = m

    fun returnsNullable(m: UMethod?): PsiElement? = m

    fun returnsFromLambda(ms: List<UMethod>): PsiElement? {
        ms.forEach { if (it.isConstructor) return it }
        val f: (UMethod) -> PsiElement = { it }
        val g = fun(m: UMethod): PsiElement { return m }
        val h = fun(m: UMethod): PsiElement = m
        ms.map { return@map it }
        return null
    }

    fun localFunctions(c: UClass) {
        fun inner(): PsiElement {
            return c
        }
        fun innerExpr(): PsiElement = c
    }

    fun defaults(c: UClass, p: PsiElement = c) {}
}

fun topLevelReturn(c: UClass): PsiClass = c

fun twoInOne(c: UClass, m: UMethod): PsiElement {
    val a: PsiElement = c
    return m
}

class CtorDefaults(c: UClass, val p: PsiElement = c, q: PsiElement = c)

fun labeledReturn(ms: List<UMethod>): PsiElement? {
    ms.forEach { if (it.isConstructor) return@labeledReturn it }
    return null
}

fun localClass(c: UClass) {
    class Local {
        fun f(): PsiElement = c
        val p: PsiElement = c
    }
    val o = object {
        fun g(): PsiElement {
            return c
        }
    }
}

fun joined(c: UClass, m: UMethod, b: Boolean): PsiElement {
    val x = if (b) c else m
    val y: PsiElement = x
    val z: PsiElement = listOf(c, m).first()
    return x
}

fun anyTarget(c: UClass, a: Any): Any {
    var v: Any = a
    if (v is PsiElement) {
        v = c
    }
    val w: Any = c
    return c
}
