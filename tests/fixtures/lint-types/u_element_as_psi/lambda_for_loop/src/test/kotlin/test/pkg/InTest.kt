package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun inTestSources(c: UClass) {
    takesPsi(c)
    val p: PsiElement = c
    val q = c as PsiElement
}
