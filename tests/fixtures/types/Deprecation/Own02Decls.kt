package d2

const val MSG = "const message"
const val MSG2 = "a" + "b"

@Deprecated("self ref")
class SelfRef {
    fun f(): SelfRef = SelfRef()
    fun g(x: SelfRef?) { f() }
}

class Outer {
    @Deprecated("old nested")
    class OldNested { @Deprecated("inner fun") fun m() {} }
    class Fine
}

@Deprecated("old outer")
class OldOuter {
    class FineNested
    object Obj { fun x() {} }
    companion object { val c = 1 }
}

open class Base {
    @Deprecated("base old") open fun f() {}
    @Deprecated("base old2") open fun g() {}
    @Deprecated("base prop") open val p: Int = 0
    fun callsImplicit() { f(); this.f() }
}

class Derived : Base() {
    override fun f() { super.f() }
    @Deprecated("derived own") override fun g() {}
    override val p: Int = 1
    fun h() { f(); g(); p }
}

class FineSub : Base()

class Ctor(@Deprecated("param dep") val a: Int, val b: Int = 0)

class Acc {
    @get:Deprecated("get only") val x: Int = 1
    @set:Deprecated("set only") var y: Int = 1
    @property:Deprecated("prop target") var z: Int = 1
    @field:Deprecated("field target") var w: Int = 1
}

@Deprecated(message = MSG) fun constMsg() {}
@Deprecated(MSG2) fun concatMsg() {}
@Deprecated("""raw "quoted" msg""") fun rawMsg() {}
@Deprecated("tab\there A \$dollar") fun escMsg() {}
@Deprecated("lvl warn", level = DeprecationLevel.WARNING) fun warnExplicit() {}
@Deprecated("a", ReplaceWith("b"), DeprecationLevel.WARNING) fun posArgs() {}

fun any(a: Any) {}
@Deprecated("int overload") fun any(a: Int) {}

fun ovl(a: Int) {}
@Deprecated("hidden ovl", level = DeprecationLevel.HIDDEN) fun ovl(a: Int, b: Int = 0) {}

@Deprecated("infix dep") infix fun Int.oldInfix(o: Int): Int = o
@Deprecated("ext prop") val String.extProp: Int get() = 1
@Deprecated("generic fn") fun <T> genFn(t: T): T = t
@Deprecated("vararg fn") fun vfn(vararg a: Int) {}
@Deprecated("lambda fn") fun lfn(f: () -> Unit) { f() }
@Deprecated("nested ctor") class WithCtors(val a: Int) {
    @Deprecated("sec ctor") constructor() : this(0)
}
class FineCtors(val a: Int) {
    @Deprecated("sec ctor2") constructor(s: String) : this(0)
    constructor() : this(0)
}
@Deprecated("ex") class OldEx : Exception()
@Deprecated("cls lit") class ClsLit
typealias AliasToOld = OldOuter
@Deprecated("annotation fun") fun annFun() {}
@Deprecated("old iface") interface OldI { fun m() }
