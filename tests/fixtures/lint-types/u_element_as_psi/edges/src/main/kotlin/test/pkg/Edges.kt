package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiMethod
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod

fun takesPsi(e: PsiElement) {}
fun PsiElement?.extNullable() {}

data class Data(val e: PsiElement, val n: Int = 0)

interface Provider {
    val element: PsiElement
}

class Impl(private val c: UClass) : Provider {
    override val element: PsiElement
        get() = c

    init {
        takesPsi(this.c)
    }
}

class Outer(val c: UClass) {
    inner class Inner {
        fun f() {
            takesPsi(this@Outer.c)
            this@Outer.c.containingFile
        }
    }
}

fun narrowedVar(psi: PsiElement, c: UClass) {
    var p: PsiElement = psi
    if (p is UClass) {
        p = c
    }
}

fun dataCopy(c: UClass, d: Data) {
    d.copy(e = c)
}

fun dataCtor(c: UClass) {
    Data(c, 1)
}

fun javaOverloads(c: UClass, m: UMethod) {
    c.findMethodBySignature(m, true)
}

fun nullableExtensions(c: UClass, cn: UClass?) {
    cn.extNullable()
    c.extNullable()
}

fun lets(cn: UClass?) {
    cn?.let { it.containingFile }
}

fun objectLiteral(c: UClass) {
    val o = object {
        fun g(): PsiElement = c
    }
    val anon = object : Provider {
        override val element: PsiElement = c
    }
}

fun templates(c: UClass, m: UMethod) {
    val text = "${c.text} ${m.name}"
}

fun mapped(c: UClass) {
    listOf(c).map { it.containingFile }
}

fun uElementCast(e: UElement) {
    (e as? UClass)?.containingFile
    (e as UClass).containingFile
}
