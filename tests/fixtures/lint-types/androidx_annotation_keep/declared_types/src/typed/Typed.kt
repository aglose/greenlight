package typed

import common.*
import java.lang.reflect.*
import kotlin.reflect.KClass

open class Foo { class Ne }
open class Sub : Shared()
class C000 { fun a(map: Map<String, Class<Foo>>) { val cc: Class<*> = map["x"]!!; cc.getMethod("m") } }
class C001 { fun a(o: Foo) { val cc: Class<*> = o.javaClass.superclass!!; cc.getMethod("m") } }
class C002 { fun a(c: Class<Foo>?) { val cc: Class<*> = c!!; cc.getMethod("m") } }
class C003 { fun a(c: Class<Foo>?) { val cc: Class<*> = (c!!); cc.getMethod("m") } }
class C004 { fun a(c: Class<Foo>?) { val cc: Class<out Any> = c!!; cc.getMethod("m") } }
class C005 { fun <T : Foo> a(k: Class<T>) { val c: Class<*>; c = k; val m = c.getMethod("m") } }
class C006 { fun a(k: Class<Foo>?) { val c: Class<*> = k?.let { it }!!; c.getMethod("m") } }
class C007 { fun a(l: List<Class<Foo>?>) { val c: Class<*> = l.firstOrNull()!!; c.getMethod("m") } }
class C008 { fun a(k: Class<Foo>?, c: Class<*> = k!!) { c.getMethod("m") } }
class C009 { fun a(k: Class<Foo>?) { val c: Class<*> = (k!!)!!; c.getMethod("m") } }
class C010 { open class Sub : Shared(); fun a(k: Class<Sub>?) { val c: Class<out Shared> = k!!; c.getMethod("m") } }
class C011 { fun a(o: Shared) { var p: Any = 1; p = o; p.javaClass.getMethod("m") } }
class C012 { open class Sub : Shared(); fun a(o: Sub) { var p: Shared = Shared(); p = o; p.javaClass.getMethod("m") } }
class C013 { open class Sub : Shared(); fun a(o: Sub) { val p: Shared; p = o; p.javaClass.getMethod("m") } }
class C014 { fun a(o: Foo, k: Class<*>, j: Class<Foo>) { val u: Class<out Any> = javaClass; u.getMethod("m") } }
class C015 { fun a(o: Foo, k: Class<*>, j: Class<Foo>) { var u: Class<out Any> = javaClass; u.getMethod("m") } }
class C016 { fun a(o: Foo, k: Class<*>, j: Class<Foo>) { val u: Class<Any> = javaClass; u.getMethod("m") } }
class C017 { private val u: Class<out Any> = javaClass; fun a() { u.getMethod("m") } }
class C018 { fun a(u: Class<out Any> = javaClass) { u.getMethod("m") } }
class C019 { fun a() { val u: Class<out Any>? = javaClass; u?.getMethod("m") } }
