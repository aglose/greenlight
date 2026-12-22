package app.accessors

import android.widget.TextView
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import app.hidden.Size

@get:JvmSynthetic
val topLevel get() = Default.copy(fontFamily = null)

class Accessors {
    @get:JvmSynthetic
    val synthetic get() = Default.copy(fontFamily = null)

    val onAccessor
        @JvmSynthetic
        get() = Default.copy(fontFamily = null)

    @JvmSynthetic
    val onProperty get() = Default.copy(fontFamily = null)

    @set:JvmSynthetic
    var setter: Any? = Default.copy(fontFamily = null)
        get() = Default.copy(fontFamily = null)
        set(value) {
            Default.copy(fontFamily = null)
            field = value
        }

    @get:JvmSynthetic
    var getter: Any? = Default.copy(fontFamily = null)
        set(value) {
            Default.copy(fontFamily = null)
            field = value
        }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val hidden get() = Default.copy(fontFamily = null)

    @JvmSynthetic
    val initialized = Default.copy(fontFamily = null)

    @field:JvmSynthetic
    val field = Default.copy(fontFamily = null)

    @get:JvmSynthetic
    val delegated by lazy { Default.copy(fontFamily = null) }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val hiddenInitialized = Default.copy(fontFamily = null)

    companion object {
        @JvmStatic
        val inferred get() = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        val nullable: Size? get() = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        @get:JvmName("renamed")
        val renamed: Size get() = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        @Deprecated("", level = DeprecationLevel.HIDDEN)
        val hidden get() = Default.copy(fontFamily = null)

        @JvmStatic
        val onAccessor
            @JvmSynthetic
            get() = Default.copy(fontFamily = null)

        @JvmStatic
        val getterOnly
            @Suppress("unused")
            get() = Default.copy(fontFamily = null)

        @JvmStatic
        private fun private(size: Size) = Default.copy(fontFamily = null)

        @JvmStatic
        @Deprecated("")
        fun deprecated() = Default.copy(fontFamily = null)

        @JvmStatic
        fun <T : Any> T.extension(): List<T> = listOf(this).also { Default.copy(fontFamily = null) }
    }
}

class Secondary(val name: String) {
    constructor(size: Size) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }

    @JvmSynthetic
    constructor(size: Int) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    constructor(size: Long) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }

    private constructor(size: Short) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }

    @JvmOverloads
    constructor(size: Double, style: RemoteTextStyle = Default.copy(fontFamily = null)) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }

    constructor(size: Float = 1f, style: RemoteTextStyle = Default.copy(fontFamily = null)) : this(Default.copy(fontFamily = null).toString()) {
        Default.copy(fontFamily = null)
    }
}

class ValueProperty(val size: Size = Size(Default.copy(fontFamily = null).hashCode()), other: Size = Size(Default.copy(fontFamily = null).hashCode()))

class Field(@JvmField val style: RemoteTextStyle = Default.copy(fontFamily = null), private val private: RemoteTextStyle = Default.copy(fontFamily = null), name: String)

class Synthetic @JvmSynthetic constructor(val style: RemoteTextStyle = Default.copy(fontFamily = null), other: RemoteTextStyle = Default.copy(fontFamily = null), name: String)

class Hidden @Deprecated("", level = DeprecationLevel.HIDDEN) constructor(val style: RemoteTextStyle = Default.copy(fontFamily = null), other: RemoteTextStyle = Default.copy(fontFamily = null), name: String)

class SyntheticGetter(@get:JvmSynthetic val style: RemoteTextStyle = Default.copy(fontFamily = null), @field:JvmSynthetic val field: RemoteTextStyle = Default.copy(fontFamily = null), name: String)

@JvmInline
value class ValueClass(val style: Any? = Default.copy(fontFamily = null))

fun setters(view: TextView, flag: Boolean) {
    view.tag = { Default.copy(fontFamily = null) }
    view.tag = object : Runnable {
        val style = Default.copy(fontFamily = null)

        override fun run() {
            Default.copy(fontFamily = null)
        }
    }
    view.tag = if (flag) Default.copy(fontFamily = null) else Default.copy(fontFamily = null)
    view.tag = view.apply { tag = Default.copy(fontFamily = null) }
    (view).tag = Default.copy(fontFamily = null)
    view.rootView.tag = Default.copy(fontFamily = null)
    view.also { it.tag = Default.copy(fontFamily = null) }.tag = 1
    view.minLines += Default.copy(fontFamily = null).hashCode()
    view.tag = run {
        fun local() = Default.copy(fontFamily = null)
        class Local(val style: RemoteTextStyle = Default.copy(fontFamily = null))
        local()
    }
    view?.tag = Default.copy(fontFamily = null)
}
