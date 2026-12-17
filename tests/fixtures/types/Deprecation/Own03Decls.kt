package d3

@Deprecated("dep fun") fun depFun() {}
@Deprecated("dep const") const val DEP_CONST = 1
@Deprecated("dep ft") val depFt: () -> Unit = {}
@Deprecated("dep alias") typealias DepAlias = String
@Deprecated("dep obj") object DepObj { val x = 1; fun y() {} }
enum class En { A, @Deprecated("old B") B }
open class Par @Deprecated("par ctor") constructor(val a: Int)
@Deprecated("data dep") data class DD(val a: Int, val b: Int)
data class DE(@Deprecated("da") val a: Int, val b: Int)
@Deprecated("dep cls") open class DepCls(val a: Int = 0) { constructor(s: String) : this(1) }
class Wrap { @Deprecated("wrap m") fun m() {} ; @Deprecated("wrap p") val p = 1 }
@Deprecated("dep ext rcv") fun Wrap.extDep() {}
fun Wrap.extFine() {}
@Deprecated("ext prop2") var Wrap.ep: Int get() = 1; set(v) {}
@Deprecated("dep delegate") class DepDel { operator fun getValue(a: Any?, p: Any?): Int = 1 }
class Member { @Deprecated("member shadow") fun depFun() {}; fun call() { depFun() } }
interface Api { @Deprecated("api dep") fun old() }
class ApiImpl : Api { override fun old() {} }
@Deprecated("x") fun String.dupName() {}
fun dupName(s: String) {}
