package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsiFix(e: PsiElement) {}

fun fFix(c: UClass) {
    takesPsiFix(c)
}
