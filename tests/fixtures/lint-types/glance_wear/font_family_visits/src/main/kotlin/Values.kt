package d.values

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

interface Named { val name: Any; fun named(): Any }

@JvmInline
value class Members(val value: Any?) : Named {
    override val name: Any get() = Default.copy(fontFamily = null)
    override fun named(): Any = Default.copy(fontFamily = null)
    val getter get() = Default.copy(fontFamily = null)
    val typed: RemoteTextStyle get() = Default.copy(fontFamily = null)
    var both: Any?
        get() = Default.copy(fontFamily = null)
        set(value) { Default.copy(fontFamily = null) }
    val String.extension get() = Default.copy(fontFamily = null)
    private val privateGetter get() = Default.copy(fontFamily = null)
    fun function() = Default.copy(fontFamily = null)
    fun parameter(style: RemoteTextStyle = Default.copy(fontFamily = null)) = style
    private fun private() = Default.copy(fontFamily = null)
    internal fun internal() = Default.copy(fontFamily = null)
    fun String.receiver() = Default.copy(fontFamily = null)
    operator fun plus(other: Members) = Default.copy(fontFamily = null)
    override fun toString() = Default.copy(fontFamily = null).toString()
    @JvmName("x") fun renamed() = Default.copy(fontFamily = null)
    fun locals() {
        class Local { val x = Default.copy(fontFamily = null); init { Default.copy(fontFamily = null) } }
        val o = object : Runnable { val y = Default.copy(fontFamily = null); override fun run() { Default.copy(fontFamily = null) } }
        fun inner() = Default.copy(fontFamily = null)
    }

    constructor(a: Int) : this(Default.copy(fontFamily = null).hashCode() as Any?)
    constructor(a: Long, b: Any = Default.copy(fontFamily = null)) : this(a as Any?) { Default.copy(fontFamily = null) }

    class Nested(val a: Int = 1) { val x = Default.copy(fontFamily = null); init { Default.copy(fontFamily = null) } }
    object Single { val x = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null); val g get() = Default.copy(fontFamily = null) }
    companion object {
        val x = Default.copy(fontFamily = null)
        val g get() = Default.copy(fontFamily = null)
        fun f() = Default.copy(fontFamily = null)
        @JvmStatic val s get() = Default.copy(fontFamily = null)
        init { Default.copy(fontFamily = null) }
    }
}

@JvmInline
private value class PrivateValue(val value: Any = Default.copy(fontFamily = null)) { val g get() = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null) }

annotation class Annotation {
    companion object { val x = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null); val g get() = Default.copy(fontFamily = null); @JvmField val h = Default.copy(fontFamily = null) }
    object O { val x = Default.copy(fontFamily = null) }
}

fun outerLocalValue() {
    @JvmInline
    value class Local(val a: Any?) { val g get() = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null) }
}
