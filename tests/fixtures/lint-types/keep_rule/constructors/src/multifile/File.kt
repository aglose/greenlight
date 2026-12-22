@file:JvmName("Zed")
@file:JvmMultifileClass
@file:Suppress("unused")

package multifile

import owners.Foo
fun c01() { Class.forName("a.b.C01") }
val c02 = Class.forName("a.b.C02")
@JvmSynthetic fun c03() { Class.forName("a.b.C03") }
@Deprecated("x", level = DeprecationLevel.HIDDEN) fun c04() { Class.forName("a.b.C04") }
private val c05 by lazy { Class.forName("a.b.C05") }
context(s: String) fun c06() { Class.forName("a.b.C06") }
val Foo.c07 get() = Class.forName("a.b.C07")
@SinceKotlin("99.0") fun c08() { Class.forName("a.b.C08") }
@Suppress("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") fun c09() { Class.forName("a.b.C09") }
fun c10() { @Suppress("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") Class.forName("a.b.C10") }
fun c11() { @android.annotation.SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") val x = Class.forName("a.b.C11") }
fun c12() {
    //noinspection ReflectionAnnotation,ReflectionWithoutKeepAnnotations
    Class.forName("a.b.C12")
}
@Suppress("all") fun c13() { Class.forName("a.b.C13") }
expect fun c14(): Any
external fun c15(): Any
fun c16() { TODO(); Class.forName("a.b.C16") }
fun c17() { return; Class.forName("a.b.C17") }
fun c18() { "Class.forName(\"a.b\")"; /* Class.forName("a.b.C18") */ }
