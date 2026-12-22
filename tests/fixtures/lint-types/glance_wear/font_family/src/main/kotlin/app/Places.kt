package app.places

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import android.widget.TextView

// UAST meets the code of some places twice, and lint reports it each time.
class DefaultValue(val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null), other: Any = RemoteTextStyle(fontFamily = null))

class AllDefaults(val size: Int = 0) {
    init {
        Default.copy(fontFamily = null)
    }

    val property = Default.copy(fontFamily = null)
}

class NoDefaults(val size: Int) {
    init {
        Default.copy(fontFamily = null)
    }

    constructor() : this(Default.copy(fontFamily = null).hashCode()) {
        Default.copy(fontFamily = null)
    }

    val byLazy by lazy { Default.copy(fontFamily = null) }
    val getter get() = Default.copy(fontFamily = null)
    var both: RemoteTextStyle = Default.copy(fontFamily = null)
        set(value) {
            field = value.copy(fontFamily = null)
        }

    companion object {
        val inCompanion = Default.copy(fontFamily = null)

        @JvmField
        val field = Default.copy(fontFamily = null)

        @JvmStatic
        val static = Default.copy(fontFamily = null)

        fun function() = Default.copy(fontFamily = null)

        @JvmStatic
        fun staticFunction() = Default.copy(fontFamily = null)
    }
}

object Single {
    val style = Default.copy(fontFamily = null)

    @JvmStatic
    fun staticFunction() = Default.copy(fontFamily = null)
}

interface Defaults {
    val style get() = Default.copy(fontFamily = null)
    fun function(style: RemoteTextStyle = Default.copy(fontFamily = null)) = style
}

enum class Entries(val style: RemoteTextStyle) {
    FIRST(RemoteTextStyle(fontFamily = null)),
    SECOND(RemoteTextStyle(fontFamily = null)) {
        override fun toString() = Default.copy(fontFamily = null).toString()
    },
}

@JvmInline
value class Wrapped(val style: Any?) {
    init {
        Default.copy(fontFamily = null)
    }

    fun function() = Default.copy(fontFamily = null)
}

@JvmOverloads
fun overloads(style: RemoteTextStyle = Default.copy(fontFamily = null)) = style.copy(fontFamily = null)

inline fun <reified T> reified() = Default.copy(fontFamily = null)

suspend fun suspends() = Default.copy(fontFamily = null)

fun assignments(view: TextView, any: Any?) {
    view.tag = Default.copy(fontFamily = null)
    view.apply { tag = Default.copy(fontFamily = null) }
    view.apply { this.tag = Default.copy(fontFamily = null) }
    var local = Default.copy(fontFamily = null)
    local = Default.copy(fontFamily = null)
    NoDefaults(1).both = Default.copy(fontFamily = null)
    view.setTag(Default.copy(fontFamily = null))
    val array = arrayOf(any)
    array[0] = Default.copy(fontFamily = null)
    val (a, b) = Default.copy(fontFamily = null) to 1
    any?.let { Default.copy(fontFamily = null) } ?: Default.copy(fontFamily = null)
    fun localFunction(style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)
    object : Thread(Default.copy(fontFamily = null).toString()) {
        override fun run() {
            Default.copy(fontFamily = null)
        }
    }
    "${Default.copy(fontFamily = null)}" + Default.copy(fontFamily = null)
    for (i in listOf(Default.copy(fontFamily = null))) Default.copy(fontFamily = null)
    when (Default.copy(fontFamily = null)) {
        Default.copy(fontFamily = null) -> Default.copy(fontFamily = null)
    }
    return Unit.also { Default.copy(fontFamily = null) }
}

class Parent(style: RemoteTextStyle = Default.copy(fontFamily = null)) : Thread(Default.copy(fontFamily = null).toString())

class Delegates(style: RemoteTextStyle) : CharSequence by Default.copy(fontFamily = null).toString()

object Initializers {
    init {
        Default.copy(fontFamily = null)
    }

    private val getter get() = Default.copy(fontFamily = null)
    val RemoteTextStyle.extension get() = copy(fontFamily = null)
}

class Statics {
    companion object {
        init {
            Default.copy(fontFamily = null)
        }

        @JvmStatic
        val getter get() = Default.copy(fontFamily = null)

        @JvmStatic
        private fun private(style: RemoteTextStyle = Default.copy(fontFamily = null)) = listOf(1).map { Default.copy(fontFamily = null) }

        @JvmStatic
        internal fun nested() {
            fun local() = Default.copy(fontFamily = null)
            val runnable = object : Runnable {
                val style = Default.copy(fontFamily = null)
                override fun run() {
                    Default.copy(fontFamily = null)
                }
            }
        }

        @kotlin.jvm.JvmStatic
        fun qualified() = Default.copy(fontFamily = null)
    }

    object NotCompanion {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }

    interface Contract {
        companion object {
            @JvmStatic
            fun static() = Default.copy(fontFamily = null)
        }
    }
}

data class Data(val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null), private var other: RemoteTextStyle = Default.copy(fontFamily = null))

sealed class Sealed(val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null)) {
    init {
        Default.copy(fontFamily = null)
    }
}

enum class Bodies {
    FIRST {
        val style = Default.copy(fontFamily = null)

        inner class Inner {
            val style = Default.copy(fontFamily = null)
        }

        override fun use() {
            class Local {
                val style = Default.copy(fontFamily = null)
            }

            val runnable = object : Runnable {
                override fun run() {
                    Default.copy(fontFamily = null)
                }
            }
        }
    };

    open fun use() {
        class Local {
            val style = Default.copy(fontFamily = null)
        }
    }

    class Nested {
        val style = Default.copy(fontFamily = null)
    }
}

fun locals() {
    class Local {
        val style = Default.copy(fontFamily = null)
    }

    val anonymous = object {
        val style = Default.copy(fontFamily = null)

        inner class Inner {
            val style = Default.copy(fontFamily = null)
        }
    }
    listOf(1).forEach {
        class InLambda(val style: RemoteTextStyle = Default.copy(fontFamily = null))
    }
}
