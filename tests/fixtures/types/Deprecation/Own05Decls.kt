package d5
@Deprecated("o") open class O(val v: Int = 0) { companion object { fun mk() = 1 } }
@Deprecated("f") fun f() {}
@Deprecated("e", level = DeprecationLevel.ERROR) fun err() {}
interface Cb { @Deprecated("cb") fun run() }
