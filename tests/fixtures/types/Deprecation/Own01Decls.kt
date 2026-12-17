package decls

import kotlin.reflect.KProperty

@Deprecated("old class")
open class OldClass {
    fun member() {}
    @Deprecated("old member") fun oldMember() {}
    companion object {
        @Deprecated("old companion fn") fun create() = OldClass()
    }
}

@Deprecated("old object")
object OldObject { val x = 1 }

@Deprecated("old alias")
typealias OldAlias = String

typealias NewAlias = OldClass

@Deprecated("old fun")
fun oldFun() {}

@Deprecated("old fun1")
fun overloaded(a: Int) {}
fun overloaded(a: String) {}

@Deprecated("old val")
val oldVal = 1

class Holder {
    @Deprecated("old prop") var oldProp: Int = 0
    var halfOld: Int = 0
        @Deprecated("old getter") get
    var halfOldSet: Int = 0
        @Deprecated("old setter") set
    @Deprecated("old ctor") constructor(x: String) : this()
    constructor()
    @Deprecated("old operator") operator fun plus(o: Holder): Holder = this
    @Deprecated("old invoke") operator fun invoke(): Int = 1
    @Deprecated("old get") operator fun get(i: Int): Int = i
    @Deprecated("old iter") operator fun iterator(): Iterator<Int> = listOf(1).iterator()
}

enum class E { A, @Deprecated("old entry") B }

@Deprecated("error one", level = DeprecationLevel.ERROR)
fun errFun() {}

@Deprecated("hidden one", level = DeprecationLevel.HIDDEN)
fun hiddenFun() {}

@Deprecated("with replace", ReplaceWith("newFun()"))
fun withReplace() {}

@Deprecated("")
fun emptyMsg() {}

@Deprecated("multi\nline")
fun multiMsg() {}

@Deprecated("ann")
annotation class OldAnn

@Deprecated("deleg")
operator fun Holder.getValue(thisObj: Any?, property: KProperty<*>): Int = 1

@Deprecated("ext")
fun String.oldExt() {}

@Deprecated("generic")
class OldGeneric<T>

@Deprecated("iface")
interface OldIface
