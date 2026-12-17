package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass

// An Android module: lint runs UElementAsPsi (Platform.JDK_SET) only on JVM modules.
fun takesPsi(e: PsiElement) {}

fun inAndroidModule(c: UClass) {
    takesPsi(c)
    val p: PsiElement = c
    val q = c as PsiElement
}
