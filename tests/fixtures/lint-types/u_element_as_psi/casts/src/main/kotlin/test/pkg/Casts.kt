package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiJvmModifiersOwner
import com.intellij.psi.PsiMethod
import com.intellij.psi.PsiModifierListOwner
import org.jetbrains.uast.UCallExpression
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UExpression
import org.jetbrains.uast.UMethod

fun uClass(): UClass = TODO()
fun <T> anything(): T = TODO()

class Casts(val prop: UElement, var mutable: UElement) {
    fun asPsi(a1: UCallExpression, a2: UCallExpression, a3: UCallExpression, a4: UCallExpression) {
        val a = a1 as PsiElement
        val b = a2 as? PsiClass
        val c = a3 is PsiElement
        val d = a4 !is PsiMethod
    }

    fun castTwice(node: UCallExpression) {
        val a = node as PsiElement
        val b = node as? PsiClass
        val c = node is PsiElement
    }

    fun arrays(es: Array<UElement>, ms: Array<UMethod>, nested: Array<Array<UElement>>, nested2: Array<Array<UElement>>, es2: Array<UElement>, outs: Array<out UClass>) {
        val a = es as Array<PsiElement>
        val b = ms as Array<PsiMethod>
        val c = nested as Array<Array<PsiElement>>
        val d = nested2 as Array<PsiElement>
        val e = es2 as PsiElement
        val f = outs as Array<PsiClass>
    }

    fun parens(n: UExpression, m: UExpression) {
        val a = (n) as PsiElement
        val b = ((m)) as? PsiElement
    }

    fun shapes(n: UClass?, m: UMethod) {
        val a = n!! as PsiClass
        val b = uClass() as PsiElement
        val c = m.uastParent as PsiElement
        val d = (m as UElement) as PsiElement
        val e = this.prop as PsiElement
        val f = prop as PsiElement
        val g = mutable as PsiElement
        val h = m.javaPsi as PsiElement
    }

    fun nullable(n: UClass?) {
        val a = n as PsiClass?
        val b = n as? PsiClass
    }

    fun otherTargets(n1: UElement, n2: UElement, n3: UElement, n4: UElement, n5: UElement, n6: List<UElement>) {
        val a = n1 as PsiModifierListOwner
        val b = n2 as PsiJvmModifiersOwner
        val c = n3 as List<PsiElement>
        val d = n4 as Any
        val e = n5 as UClass
        val f = n6 as List<PsiElement>
    }

    fun <T : PsiElement> generic(n: UElement): T = n as T

    fun inWhen(n: UElement, m: UElement) {
        when (n) {
            is PsiClass -> {}
            else -> {}
        }
        when {
            m is PsiMethod -> {}
        }
    }

    fun inLambda(ns: List<UElement>) {
        ns.forEach { val a = it as PsiElement }
    }
}

fun UElement.ext() {
    val a = this as PsiElement
}

fun twice(n: UElement, m: UElement) {
    val a = n as PsiElement
    val b = m as PsiElement
}
