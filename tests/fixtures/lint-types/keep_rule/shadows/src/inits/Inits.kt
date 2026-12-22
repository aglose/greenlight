package inits

import java.lang.reflect.Method
import java.lang.reflect.Constructor

class Foo { fun x() {} }

class I1 { private val m: Method; init { m = Foo::class.java.getDeclaredMethod("i1") }; init { m.invoke(null) } }
class I2 { private val m: Method; init { m = Foo::class.java.getDeclaredMethod("i2"); m.invoke(null) } }
class I3 { val m: Method; init { m = Foo::class.java.getDeclaredMethod("i3") }; init { m.invoke(null) } }
class I4 { var m: Method? = null; init { m = Foo::class.java.getDeclaredMethod("i4") }; init { m!!.invoke(null) } }
class I5 { private var m: Method? = null; fun f() { m = Foo::class.java.getDeclaredMethod("i5"); m!!.invoke(null) } }
class I6 { private lateinit var m: Method; fun f() { m = Foo::class.java.getDeclaredMethod("i6"); m.invoke(null) } }
class I7 { lateinit var m: Method; fun f() { m = Foo::class.java.getDeclaredMethod("i7"); m.invoke(null) } }
class I8 { private val m = Foo::class.java.getDeclaredMethod("i8"); init { m.invoke(null) } }
class I9 { private val m by lazy { Foo::class.java.getDeclaredMethod("i9") }; init { m.invoke(null) } }
class J1 { private val c: Class<*>; init { c = Foo::class.java }; init { c.getMethod("j1") } }
class J2 { private val c: Class<*>; init { c = Foo::class.java }; constructor() { c.getMethod("j2") } }
class J3 { private var c: Class<*>? = null; init { c!!.getMethod("j3") }; constructor() { c = Foo::class.java } }
class J4 { private var c: Class<*>; constructor() { c = Foo::class.java; c.getMethod("j4") } }
class J5(a: Class<*> = Foo::class.java) { init { a.getMethod("j5") } }
class J6(private val a: Class<*> = Foo::class.java) { init { a.getMethod("j6") }; fun f() { a.getMethod("j6b") } }
class J7 { private val m: Method; init { m = Foo::class.java.getDeclaredMethod("j7") }; constructor() { m.invoke(null) } }
class J8 { private val m: Method; constructor() { m = Foo::class.java.getDeclaredMethod("j8"); m.invoke(null) } }
class J9 { private val m: Constructor<*>; init { m = Foo::class.java.getDeclaredConstructor() }; init { m.newInstance() } }
class K1 { private var c: Class<*>? = null; fun f(b: Boolean) { if (b) c = Foo::class.java; c!!.getMethod("k1") } }
class K2 { fun f(b: Boolean) { val c: Class<*>; if (b) c = Foo::class.java else c = String::class.java; c.getMethod("k2") } }
class K3 { fun f(b: Boolean) { val c: Class<*>; if (b) c = String::class.java else c = Foo::class.java; c.getMethod("k3") } }
class K4 { fun f(b: Boolean) { var c: Class<*> = Foo::class.java; c.getMethod("k4"); c = String::class.java } }
class K5 { fun f(b: Boolean) { when (val c = Foo::class.java) { else -> c.getMethod("k5") } } }
