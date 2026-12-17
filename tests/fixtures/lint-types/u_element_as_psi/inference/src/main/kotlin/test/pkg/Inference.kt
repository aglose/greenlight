package test.pkg

import com.intellij.psi.PsiElement
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UMethod

fun takesPsi(e: PsiElement) {}
fun takesPsiArr(e: Array<out PsiElement>) {}
fun <T> identity(t: T): T = t

typealias UC = UClass

object Invoker {
    operator fun invoke(e: PsiElement) {}
}

class Wrapper<T>(val value: T)

fun generics(c: UClass, cn: UClass?, m: UMethod, w: Wrapper<UClass>, alias: UC) {
    takesPsi(requireNotNull(cn))
    takesPsi(checkNotNull(cn))
    takesPsi(run { c })
    takesPsi(c.let { it })
    takesPsi(c.also { })
    takesPsi(c.apply { })
    takesPsi(identity(c))
    takesPsi(w.value)
    takesPsi(alias)
    takesPsiArr(arrayOf(c))
    takesPsiArr(arrayOf(c, m))
    takesPsi(maxOf(c, c, compareBy { it.name }))
    val a: PsiElement = run { c }
    val b: PsiElement = identity(c)
    val d: Array<out PsiElement> = arrayOf(c)
    val e: Array<PsiElement> = arrayOf(c)
    Invoker(c)
}

fun localFun(c: UClass) {
    fun inner(p: PsiElement) {}
    inner(c)
}

fun collections(c: UClass, list: MutableList<PsiElement>, map: MutableMap<String, PsiElement>) {
    list.add(c)
    map["k"] = c
    map.put("k", c)
}
