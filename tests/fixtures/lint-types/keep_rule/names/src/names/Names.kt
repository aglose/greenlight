package names

import java.lang.Class.forName

const val TOP = "a.b.Top"
val TOP_VAL = "a.b.TopVal"
val TOP_GET: String get() = "a.b.TopGet"
var TOP_VAR = "a.b.TopVar"

interface Bar
interface Gen<T>
class Outer { class Nested }

class Names(val prop: String) {
    val member = "a.b.Member"
    private val privateMember = "a.b.PrivateMember"

    fun literal() { Class.forName("a.b.C") }
    fun dollar() { Class.forName("a.b.C\$D") }
    fun raw() { Class.forName("""a.b.Raw""") }
    fun noPackage() { Class.forName("Foo") }
    fun platform() { Class.forName("android.view.GhostView") }
    fun java() { Class.forName("java.lang.String") }
    fun arrayName() { Class.forName("[Ljava.lang.String;") }
    fun empty() { Class.forName("") }
    fun orgJson() { Class.forName("org.json.JSONObject") }
    fun orgOther() { Class.forName("org.example.Other") }
    fun comAndroid() { Class.forName("com.android.internal.R") }
    fun top() { Class.forName(TOP) }
    fun topVal() { Class.forName(TOP_VAL) }
    fun topGet() { Class.forName(TOP_GET) }
    fun topVar() { Class.forName(TOP_VAR) }
    fun member() { Class.forName(member) }
    fun privateMember() { Class.forName(privateMember) }
    fun ctorProp() { Class.forName(prop) }
    fun companion() { Class.forName(NAME) }
    fun companionQualified() { Class.forName(Names.NAME) }
    fun companionVal() { Class.forName(NAME_VAL) }
    fun param(name: String) { Class.forName(name) }
    fun nullableParam(name: String?) { Class.forName(name!!) }
    fun local() { val n = "a.b.Local"; Class.forName(n) }
    fun localVar() { var n = "a.b.Local"; Class.forName(n) }
    fun localReassigned() { var n = "a.b.Local"; n = "a.b.Second"; Class.forName(n) }
    fun localConditional(b: Boolean) { var n = "a.b.Local"; if (b) { n = "a.b.Second" }; Class.forName(n) }
    fun localLater() { val n: String; n = "a.b.Later"; Class.forName(n) }
    fun localFromParam(p: String) { val n = p; Class.forName(n) }
    fun localFromCall(p: String) { val n = p.trim(); Class.forName(n) }
    fun concat() { Class.forName("a.b." + "Concat") }
    fun concatConst() { Class.forName(TOP + "Concat") }
    fun concatParam(p: String) { Class.forName("a.b." + p) }
    fun template(p: String) { Class.forName("a.b.$p") }
    fun templateConst() { Class.forName("$TOP.X") }
    fun call() { Class.forName(compute()) }
    fun compute() = "a.b.Compute"
    fun trim() { Class.forName("""a.b.Trim""".trimIndent()) }
    fun className() { Class.forName(Bar::class.java.name) }
    fun canonicalName() { Class.forName(Bar::class.java.canonicalName!!) }
    fun qualifiedName() { Class.forName(Bar::class.qualifiedName!!) }
    fun ifElse(b: Boolean) { Class.forName(if (b) "a.b.X" else "a.b.Y") }
    fun elvis(p: String?) { Class.forName(p ?: "a.b.Elvis") }
    fun threeArgs(l: ClassLoader) { Class.forName("a.b.Three", true, l) }
    fun imported() { forName("a.b.Imported") }
    fun fq() { java.lang.Class.forName("a.b.Fq") }
    fun paren() { (Class.forName("a.b.Paren")) }
    fun named(x: String) = Class.forName("a.b.ExprBody")
    fun viaLoader(l: ClassLoader) { l.loadClass("a.b.ViaLoader") }

    fun castTo(n: String) = Class.forName(n) as Class<Bar>
    fun castToKnown() = Class.forName("a.b.C") as Class<Bar>
    fun castSafe(n: String) = Class.forName(n) as? Class<Bar>
    fun castOut(n: String) = Class.forName(n) as Class<out Bar>
    fun castIn(n: String) = Class.forName(n) as Class<in Bar>
    fun castStar(n: String) = Class.forName(n) as Class<*>
    fun castGen(n: String) = Class.forName(n) as Class<Gen<String>>
    fun castList(n: String) = Class.forName(n) as Class<List<String>>
    fun castString(n: String) = Class.forName(n) as Class<String>
    fun castInt(n: String) = Class.forName(n) as Class<Int>
    fun castAny(n: String) = Class.forName(n) as Class<Any>
    fun castNested(n: String) = Class.forName(n) as Class<Outer.Nested>
    fun castArray(n: String) = Class.forName(n) as Class<Array<Bar>>
    fun castParen(n: String) = (Class.forName(n)) as Class<Bar>
    fun castAny2(n: String) = Class.forName(n) as Any
    fun castLater(n: String): Class<Bar> { val c = Class.forName(n); return c as Class<Bar> }
    fun castMap(n: String) = Class.forName(n) as Map<String, Bar>
    fun <T> castParam(n: String) = Class.forName(n) as Class<T>
    fun <T : Bar> castBounded(n: String) = Class.forName(n) as Class<T>
    fun sub(n: String) = Class.forName(n).asSubclass(Bar::class.java)
    fun subString(n: String) = Class.forName(n).asSubclass(CharSequence::class.java)
    fun subInt(n: String) = Class.forName(n).asSubclass(Int::class.java)
    fun subGen(n: String) = Class.forName(n).asSubclass(Gen::class.java)
    fun subNested(n: String) = Class.forName(n).asSubclass(Outer.Nested::class.java)
    fun subVar(n: String, c: Class<Bar>) = Class.forName(n).asSubclass(c)
    fun subSafe(n: String) = Class.forName(n)?.asSubclass(Bar::class.java)
    fun kotlinOf(n: String) = Class.forName(n).kotlin
    fun typedLocal(n: String) { val c: Class<Bar> = Class.forName(n) as Class<Bar>; c.name }
    fun newInstance(n: String) = Class.forName(n).newInstance()
    fun newInstanceCast(n: String) = Class.forName(n).newInstance() as Bar
    fun newInstanceKnown() = Class.forName("a.b.C").newInstance() as Bar
    fun simple(n: String) = Class.forName(n).simpleName

    companion object {
        const val NAME = "a.b.Companion"
        private val NAME_VAL = "a.b.CompanionVal"
    }
}
