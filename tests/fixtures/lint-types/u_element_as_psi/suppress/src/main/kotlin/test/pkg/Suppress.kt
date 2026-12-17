package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

fun takesPsi(e: PsiElement) {}

@Suppress("UElementAsPsi")
fun onFunction(n: UClass) {
    takesPsi(n)
}

fun onStatement(n: UClass) {
    @Suppress("UElementAsPsi")
    takesPsi(n)
    takesPsi(n)
}

fun onVariable(n: UClass) {
    @Suppress("UElementAsPsi")
    val p: PsiElement = n
    val q: PsiElement = n
}

@Suppress("UElementAsPsi")
class OnClass(val n: UClass) {
    val p: PsiElement = n
}

fun noinspection(n: UClass) {
    //noinspection UElementAsPsi
    takesPsi(n)
}

@Suppress("all")
fun all(n: UClass) {
    takesPsi(n)
}
