package u6

import d6.*

@OldAnn2("x") fun annotated2() {}

class Recv
fun Plain.ext() {}
fun GenPlain<Int>.ext2() {}
fun typed(
    a: (Plain) -> Unit,
    b: Map<String, List<Plain>>,
    c: Array<Plain?>,
    d: GenPlain<Plain>?,
    e: suspend Plain.() -> Unit,
    f: PlainAlias,
    g: FineAlias,
    h: ErrCls?,
    i: () -> GenPlain<*>,
) {}
fun <T> bounded(t: T) where T : Plain {}
class Holds<T : DepI>(val t: T)
class ImplI : DepI { fun call() { super<DepI>.m() } }
class Both2 : Both()
val bothRef = Both()
val objRef = DepObj6
fun calls(op: Opened, os: OpenedSub, ol: OpenedLeaf) {
    qualified()
    named()
    namedRev()
    concat()
    escapes()
    escapes2()
    rawMulti()
    joined()
    javaAnn()
    op.od()
    op.fd()
    os.od()
    os.fd()
    ol.od()
    ol.fd()
    overloaded6(1)
    overloaded6("s")
    same6(1)
    same6("s")
    topGen<Plain>()
    WithCompanion.make()
    Plain()
    GenPlain<Plain>()
    `ticked name`()
    val e = OldEnum.A
    val x: OldEnum? = null
    val lam = { p: Plain -> p }
    val anon = object : DepI {}
    try {} catch (t: Throwable) {}
    val cast = (null as Plain?) as? GenPlain<String>
    @Deprecated("local") fun localDep() {}
    localDep()
    class LocalCls { @Deprecated("local member") fun lm() {} ; fun use() { lm() } }
    LocalCls().lm()
}
typealias UsesAlias = PlainAlias
typealias UsesFine = Map<Plain, FineAlias>
