package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod

fun takesPsi(e: PsiElement) {}
fun takesPsiN(e: PsiElement?) {}

fun afterIs(n: UElement) {
    if (n is PsiElement) {
        takesPsi(n)
    }
}

fun afterAs(n: UElement) {
    takesPsi(n as PsiElement)
    takesPsi(n)
    takesPsi(n as PsiElement)
}

fun afterNotIs(n: UElement) {
    if (n !is PsiElement) return
    takesPsi(n)
}

fun narrowedToUClass(n: UElement) {
    if (n is UClass) {
        takesPsi(n)
    }
}

fun narrowedByWhen(n: UElement) {
    when (n) {
        is UMethod -> takesPsi(n)
        is UClass -> takesPsiN(n)
        else -> {}
    }
}

fun alreadyPsi(n: UClass) {
    if (n is PsiElement) {
        takesPsi(n)
    }
    if (n is PsiClass) {
        takesPsi(n)
    }
}

fun nullChecked(n: UClass?) {
    if (n != null) {
        takesPsi(n)
    }
    takesPsiN(n)
}

fun reassigned(start: UElement, other: UClass) {
    var n: UElement = start
    n = other
    takesPsi(n)
}

fun stillUElement(n: UElement) {
    if (n is PsiElement) {
        val p: PsiElement = n
    }
    val q = n as? PsiElement ?: return
    takesPsi(q)
}

class Holder(var n: UElement, val m: UElement) {
    fun f() {
        if (n is UClass) takesPsi(n as UClass)
        if (m is UClass) takesPsi(m)
    }
}
