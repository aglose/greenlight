package narrowed

import common.*
import java.lang.reflect.*
import kotlin.reflect.KClass

open class Foo { class Ne }
open class Sub : Shared()
class C000 { fun <T> a(c: Class<T>) { var cc: Class<*>? = null; cc = c; val m = cc.getMethod("m") } }
class C001 { fun a(c: Class<Foo>?) { val m: Method? = c?.getMethod("m"); with(m!!) { invoke(null) } } }
class C002 { fun a(c: Class<Foo>) { val m = c.getMethod("m"); with(m!!) { invoke(null) } } }
class C003 { fun a(c: Class<Foo>) { with(c.getMethod("m")!!) { invoke(null) } } }
class C004 { fun a(c: Class<Foo>) { val m = c.getMethod("m"); with(m as Method) { invoke(null) } } }
class C005 { fun a(c: Class<Foo>) { val m = c.getMethod("m"); with(m ?: return) { invoke(null) } } }
class C006 { fun <T : Foo> a(k: Class<T>) { var c: Class<*>? = null; c = k; listOf(1).forEach { val m = c.getMethod("m") } } }
class C007 { fun a(k: Class<out Foo>) { k as Class<Shared>; k.getMethod("m") } }
class C008 { val p: Class<*>? = null; fun a(k: Class<Foo>?) { val c: Class<out Any?> = k!!; c.getMethod("m") } }
class C009 { private val p: Class<*> = kk()!!; fun kk(): Class<Foo>? = null; fun a() { p.getMethod("m") } }
class C010 { fun a(o: Foo) { var c: Class<*>? = null; c = o.javaClass; c.getMethod("m") } }
class C011 { open class Sub : Shared(); fun a(k: Class<out Shared>) { if (k == Sub::class.java) k.getMethod("m") } }
class C012 { open class Sub : Shared(); fun a(k: Class<out Shared>) { if (k === Sub::class.java) { k.getMethod("m").invoke(null) } } }
class C013 { open class Sub : Shared(); fun a(k: Class<out Shared>) { when (k) { Sub::class.java -> k.getMethod("m"); else -> k.getMethod("n") } } }
class C014 { open class Sub : Shared(); fun a(k: Class<out Shared>) { when { k == Sub::class.java -> k.getMethod("m") } } }
class C015 { open class Sub : Shared(); fun a(k: Class<out Shared>, l: Class<Sub>) { if (k != l) return; k.getMethod("m") } }
class C016 { open class Sub : Shared(); fun a(k: Class<out Shared>, l: Class<Sub>) { require(k == l); k.getMethod("m") } }
class C017 { open class Sub : Shared(); fun a(k: Class<out Shared>) { (k as Class<Sub>).newInstance(); k.getMethod("m") } }
class C018 { open class Sub : Shared(); fun a(k: Class<out Shared>) { val s = k as Class<Sub>; k.getMethod("m") } }
class C019 { open class Sub : Shared(); fun a(k: Class<out Shared>) { val s = k as? Class<Sub>; if (s != null) k.getMethod("m") } }
class C020 { open class Sub : Shared(); fun a(k: Class<out Shared>) { val s = k as? Class<Sub> ?: return; k.getMethod("m") } }
class C021 { fun a(c: Class<Foo>) { if (c == Shared::class.java) c.getMethod("m") } }
class C022 { fun a(d: Class<*>) { val e = Class.forName("a.b.X"); if (e == Foo::class.java) e.getMethod("m") } }
class C023 { private val e: Class<*> = Class.forName("a.b.X"); fun a() { if (e == Foo::class.java) e.getMethod("m") } }
class C024 { private val e: Class<*> = Shared::class.java; fun a() { if (e == Foo::class.java) e.getMethod("m") } }
class C025 { val e: Class<out Shared> = Shared::class.java; fun a() { if (e == Foo::class.java) e.getMethod("m") } }
class C026 { fun a(b: Box<Class<out Shared>>) { if (b.v == Foo::class.java) b.v.getMethod("m") } }
class C027 { open class Sub : Shared(); fun a(o: Shared) { val s = o as? Sub ?: return; o.javaClass.getMethod("m") } }
class C028 { open class Sub : Shared(); fun a(o: Shared) { val s = o as? Sub; if (s != null) o.javaClass.getMethod("m") } }
class C029 { open class Sub : Shared(); fun a(o: Shared) { if ((o as? Sub) != null) o.javaClass.getMethod("m") } }
class C030 { open class Sub : Shared(); fun a(o: Shared) { if ((o as? Sub)?.f == 1) o.javaClass.getMethod("m") } }
class C031 { open class Sub : Shared(); fun a(o: Shared, p: Sub) { if (o === p) o.javaClass.getMethod("m") } }
class C032 { fun a(o: Any?, p: Foo) { if (p === o) o.javaClass.getMethod("m") } }
class C033 { fun a(o: Shared) { var p: Any? = null; p = Foo(); p.javaClass.getMethod("m") } }
class C034 { fun a(k: KClass<out Shared>) { k as KClass<Sub>; k.java.getMethod("m") }; open class Sub : Shared() }
class C035 { fun a(k: Class<out Shared>) { val c = k; if (c == Sub::class.java) k.getMethod("m") }; open class Sub : Shared() }
class C036 { fun a(k: Class<out Shared>) { val c = k; if (k == Sub::class.java) c.getMethod("m") }; open class Sub : Shared() }
class C037 { fun a(k: Class<out Shared>) { val c: Class<out Shared>; c = k; if (k == Sub::class.java) c.getMethod("m") }; open class Sub : Shared() }
class C038 { fun a(k: Class<out Shared>) { var c = k; if (k == Sub::class.java) c.getMethod("m") }; open class Sub : Shared() }
class C039 { fun a(k: Class<out Shared>) { if (k == Sub::class.java) k.let { it.getMethod("m") } }; open class Sub : Shared() }
class C040 { fun a(k: Class<out Shared>) { if (k == Sub::class.java) k.run { getMethod("m") } }; open class Sub : Shared() }
class C041 { fun a(k: Class<out Shared>) { if (k == Sub::class.java) with(k) { getMethod("m") } }; open class Sub : Shared() }
class C042 { fun a(k: Class<out Shared>) { if (k == Sub::class.java) { val d = k; d.getMethod("m") } }; open class Sub : Shared() }
class C043 { fun a(k: Class<out Shared>) { if (k == Sub::class.java) { val d = k.declaredMethods; d.forEach { it.invoke(null) } } }; open class Sub : Shared() }
class C044 { fun a(k: Class<out Shared>) { if (Sub::class.java == k) k.getMethod("m") }; open class Sub : Shared() }
class C045 { fun a(k: Class<out Shared>) { val b = Sub::class.java == k; if (b) k.getMethod("m") }; open class Sub : Shared() }
class C046 { fun <T : Shared> a(k: Class<T>): T { if (k == Sub::class.java) return k.getConstructor().newInstance(); error("") }; open class Sub : Shared() }
class C047 { fun <T : Shared> a(k: Class<T>): T = when (k) { Sub::class.java -> k.getConstructor().newInstance(); else -> k.getDeclaredConstructor().newInstance() }; open class Sub : Shared() }
class C048 { fun a(k: Class<Foo>) { k.run { if (this == Sub::class.java) { getMethod("m"); k.getMethod("n") } } } }
class C049 { fun Class<Foo>.a() { if (this == Sub::class.java) { getMethod("m"); this.getMethod("n") } } }
class C050 { fun a(k: Class<Foo>) { (k as Class<Sub>).let { k.getMethod("m") } } }
class C051 { fun a(k: Class<Foo>) { (k as Class<Sub>).getMethod("m"); k.getMethod("n") } }
class C052 { fun a(k: Class<out Shared>) { val m = when (k) { Sub::class.java -> k.getMethod("m"); else -> k.getMethod("n") }; m.invoke(null) } }
class C053 { fun a(k: Class<out Shared>) { when (val z = k) { Sub::class.java -> { k.getMethod("m"); z.getMethod("n") } } } }
class C054 { val v: Class<out Shared> = Sub::class.java; fun a() { if (v == Sub::class.java) { v.getMethod("m"); this.v.getMethod("n") } } }
class C055 { val v: Class<out Shared> = Sub::class.java; fun a() { if (this.v == Foo::class.java) { v.getMethod("m"); this.v.getMethod("n") } } }
class C056 { val v: Class<out Shared> = Sub::class.java; val w = if (v == Foo::class.java) v.getMethod("m") else v.getMethod("n") }
class C057 { fun a(k: Class<out Shared>) { do { val z = k } while (z != Sub::class.java); k.getMethod("m") } }
class C058 { fun a(k: Class<out Shared>) { while (k != Sub::class.java) { }; k.getMethod("m") } }
class C059 { fun a(k: Class<out Shared>) { while (true) { if (k == Foo::class.java) break }; k.getMethod("m") } }
class C060 { fun a(k: Class<out Shared>) { val g = { if (k == Foo::class.java) k.getMethod("m") else null } } }
class C061 { fun a(k: Class<out Shared>) { listOf(k).forEach { if (it == Foo::class.java) it.getMethod("m") else it.getMethod("n") } } }
class C062 { fun a(k: Pair<Class<out Shared>, Int>) { if (k.first == Foo::class.java) k.first.getMethod("m") } }
class C063 { fun a(k: Class<Foo>?) { when (k) { null -> k.getMethod("m"); else -> k.getMethod("n") } } }
class C064 { fun a(k: Class<Foo>?) { if (k == null) { k?.getMethod("m") }; if (k != null) return; k?.getMethod("n") } }
class C065 { fun a(k: Class<Foo>?) { if (k == null || k.getMethod("m") == null) { }; if (k != null && k.getMethod("n") != null) { }; val q = k == null && k!!.getMethod("o") == null } }
class C066 { fun a(k: Class<Foo>?) { require(k == null); k!!.getMethod("m") } }
class C067 { fun a(k: Class<Foo>?) { val b = k == null; if (b) { k!!.getMethod("m") }; if (!b) k.getMethod("n") } }
class C068 { fun a(k: Class<Foo>?) { while (k != null) { }; k!!.getMethod("m") } }
class C069 { fun a(k: Class<Foo>?) { val d = k; if (d == null) { k!!.getMethod("m") }; if (d != null) { return } else { k!!.getMethod("n") } } }
class C070 { fun a(z: Class<Foo>) { var k: Class<Foo>? = z; k = null; k!!.getMethod("m"); k?.getMethod("n") } }
class C071 { fun a(k: Class<Foo>?): Any? { return if (k == null) k?.getMethod("m") else k.getMethod("n") } }
class C072 { fun a(k: Class<Foo>?) { if (k != null) { return }; k?.getMethod("m"); run { k?.getMethod("n") } } }
class C073 { fun a(o: Shared?) { if (o != null) return; o!!.javaClass.getMethod("n") } }
class C074 { fun a(o: Shared?) { o ?: o!!.javaClass.getMethod("n"); if (o == null) o!!.javaClass.getMethod("m") } }
class C075 { fun a(k: Class<out Shared>) { if (k == null) return; k.getMethod("m") } }
class C076 { fun a(k: Class<Foo>) { val u = k; u.getMethod("m").invoke(null) } }
class C077 { fun a(k: Class<Foo>) { if (k.isInterface) return; k.getMethod("m") } }
class C078 { fun a(k: Class<out Shared>) { k.getMethod("m"); if (k == Foo::class.java) return } }
class C079 { fun a(o: Any) { val c = o as Class<Foo>; c.getMethod("m") } }
