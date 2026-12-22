package star

import shadow.*
import java.lang.reflect.*
fun f1() { Class.forName("a.b.F1") }
fun f2() { Foo::class.java.getMethod("f2").invoke(null) }
fun f3(m: Method) { m.invoke(null) }
