package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiModifierListOwner
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod
import org.jetbrains.uast.toUElement

fun takesOwner(e: PsiModifierListOwner) {}
fun takesPsi(e: PsiElement) {}
fun takesU(e: UElement?) {}

fun allowed(c: UClass, m: UMethod, psi: PsiElement, psiClass: PsiClass) {
    takesOwner(c)
    takesOwner(m)
    val o: PsiModifierListOwner = c
    val p = c as PsiModifierListOwner
    takesPsi(c.javaPsi)
    takesPsi(m.sourcePsi!!)
    val u = psi as UElement
    val uc = psiClass as UClass
    takesU(psi.toUElement())
    takesPsi(psi)
    takesPsi(psiClass)
    val n: PsiElement? = null
    takesU(c)
    val owners: Array<PsiModifierListOwner> = arrayOf(c)
}
