package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsi(e: PsiElement) {}

fun checks(c: UClass) {
    takesPsi(c)
    val p: PsiElement = c
    c.containingFile
}
