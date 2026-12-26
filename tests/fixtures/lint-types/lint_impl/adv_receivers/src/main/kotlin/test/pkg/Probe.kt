package test.pkg

import org.jetbrains.kotlin.descriptors.ClassDescriptor
import org.jetbrains.uast.kotlin.KotlinUCallExpression
class Local { class ClassDescriptor }
fun wrong(a: ClassDescriptor, b: KotlinUCallExpression) = a.toString() + b.toString()
fun local(a: Local.ClassDescriptor) = a.toString()
@Suppress("KotlincFE10") fun suppressed(a: ClassDescriptor) = a.toString()
class Visitor {
    fun references(x: Any, parameter: ClassDescriptor) {
        val fe10 = ClassDescriptor::class
        val impl = x is KotlinUCallExpression
        val k1 = KotlinUCallExpression::class
        val shadow = x is Local.ClassDescriptor
    }
}
