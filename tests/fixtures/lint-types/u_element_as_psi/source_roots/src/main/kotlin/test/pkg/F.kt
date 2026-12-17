package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsiMain(e: PsiElement) {}

fun fMain(c: UClass) {
    takesPsiMain(c)
}
