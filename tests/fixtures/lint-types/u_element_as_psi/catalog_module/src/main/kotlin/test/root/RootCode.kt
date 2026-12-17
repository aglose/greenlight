package test.root

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

// The root module does not apply com.android.lint: lint does not run here.
fun takesPsiRoot(e: PsiElement) {}

fun rootCode(c: UClass) {
    takesPsiRoot(c)
    val p: PsiElement = c
    c.containingFile
}
