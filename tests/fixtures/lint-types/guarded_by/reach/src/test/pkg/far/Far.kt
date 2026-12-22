package test.pkg.far

open class Far {
    fun pad0(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad1(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad2(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad3(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad4(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad5(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad6(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad7(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad8(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad9(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad10(a: Int, b: Int): Int = if (a > b) a - b else b - a
    fun pad11(a: Int, b: Int): Int = if (a > b) a - b else b - a

    // Its type is not known, and it stands further into its file than `Short.kt` is long.
    fun lockOfFar() = missing()
}
