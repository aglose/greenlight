package d6

const val PART = "part"
const val JOINED = PART + " joined"

@Deprecated("old ann2") annotation class OldAnn2(val v: String)
@Deprecated("plain") class Plain
@Deprecated("generic plain") class GenPlain<T>
@kotlin.Deprecated("qualified") fun qualified() {}
@Deprecated(message = "named", level = DeprecationLevel.WARNING) fun named() {}
@Deprecated(level = DeprecationLevel.WARNING, message = "named rev") fun namedRev() {}
@Deprecated("x" + "y") fun concat() {}
@Deprecated("uni \u0041 q \" b \\ n") fun escapes() {}
@Deprecated("tab\tdollar \$x") fun escapes2() {}
@Deprecated("""raw
second line""") fun rawMulti() {}
@Deprecated(JOINED) fun joined() {}
@Deprecated("err", level = DeprecationLevel.ERROR) class ErrCls
@Deprecated("hid", level = DeprecationLevel.HIDDEN) class HidCls
@Deprecated("dep plain alias") typealias PlainAlias = Plain
@Deprecated("dep fine alias") typealias FineAlias = Fine
class Fine
@Deprecated("ctor and class") open class Both @Deprecated("both ctor") constructor()
@Deprecated("dep obj") object DepObj6
@Deprecated("dep iface") interface DepI { fun m() {} }
open class Opened { @Deprecated("open dep") open fun od() {} ; @Deprecated("final dep") fun fd() {} }
class OpenedSub : Opened() { override fun od() {} }
open class OpenedMid : Opened()
class OpenedLeaf : OpenedMid()
@java.lang.Deprecated fun javaAnn() {}
fun overloaded6(a: Int) {}
@Deprecated("ovl str") fun overloaded6(a: String) {}
@Deprecated("ovl same") fun same6(a: Int) {}
@Deprecated("ovl same") fun same6(a: String) {}
@Deprecated("top generic") fun <T> topGen(): T? = null
class WithCompanion { companion object { @Deprecated("comp") fun make() = WithCompanion() } }
@Deprecated("enum dep") enum class OldEnum { A }
@Deprecated("dep `ticked`") fun `ticked name`() {}
