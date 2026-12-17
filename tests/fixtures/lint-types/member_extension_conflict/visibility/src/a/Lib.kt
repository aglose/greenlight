package a
interface I { fun m(); fun h(); fun dep(); fun pv(); fun two(); fun nl(x: String?) }
open class Base { open fun sup() {} }
object Obj { fun om() {} }
class Holder(val i: I?)
