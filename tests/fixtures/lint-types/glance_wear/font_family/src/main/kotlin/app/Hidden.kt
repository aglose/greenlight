package app.hidden

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

// What has no JVM signature Java can call, and the other places a class's code can be.
@JvmInline
value class Size(val value: Int)

fun parameter(size: Size) = Default.copy(fontFamily = null)

fun Size.receiver() = Default.copy(fontFamily = null)

fun result(): Size {
    Default.copy(fontFamily = null)
    return Size(1)
}

val Size.extension get() = Default.copy(fontFamily = null)

var size: Size = Size(Default.copy(fontFamily = null).hashCode())
    get() = Size(Default.copy(fontFamily = null).hashCode())
    set(value) {
        Default.copy(fontFamily = null)
        field = value
    }

@JvmSynthetic
fun synthetic() = Default.copy(fontFamily = null)

@Deprecated("", level = DeprecationLevel.HIDDEN)
fun hidden() = Default.copy(fontFamily = null)

private fun private(size: Size) = Default.copy(fontFamily = null)

class ValueConstructor(val size: Size, val style: RemoteTextStyle = Default.copy(fontFamily = null)) : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }

    val property = Default.copy(fontFamily = null)
    fun member(size: Size, style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)

    companion object {
        @JvmStatic
        fun static(size: Size) = Default.copy(fontFamily = null)
    }
}

class ValueDefaults(val size: Size = Size(1), val style: RemoteTextStyle = Default.copy(fontFamily = null)) : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }
}

class PrivateConstructor private constructor(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
    init {
        Default.copy(fontFamily = null)
    }
}

class InternalConstructor internal constructor(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
    init {
        Default.copy(fontFamily = null)
    }
}

class OverloadedConstructor @JvmOverloads constructor(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
    init {
        Default.copy(fontFamily = null)
    }
}

class NoConstructor {
    init {
        Default.copy(fontFamily = null)
    }
}

class SecondaryOnly : Thread {
    init {
        Default.copy(fontFamily = null)
    }

    val property = Default.copy(fontFamily = null)

    constructor() : super(Default.copy(fontFamily = null).toString())
    constructor(name: String) : super(name)
}

enum class Entry(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
    FIRST {
        init {
            Default.copy(fontFamily = null)
        }

        val lazy by lazy { Default.copy(fontFamily = null) }
    },
    ;

    init {
        Default.copy(fontFamily = null)
    }
}

interface Interface {
    fun value(size: Size) = Default.copy(fontFamily = null)
    fun Size.value() = Default.copy(fontFamily = null)
}

abstract class Abstract(private val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
    abstract val other: RemoteTextStyle

    init {
        Default.copy(fontFamily = null)
    }

    private inner class Inner(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
        init {
            Default.copy(fontFamily = null)
        }
    }
}

fun local(size: Size) {
    val anonymous = object : Runnable {
        init {
            Default.copy(fontFamily = null)
        }

        val getter get() = Default.copy(fontFamily = null)

        override fun run() = Unit
    }

    class Local(val style: RemoteTextStyle = Default.copy(fontFamily = null)) {
        init {
            Default.copy(fontFamily = null)
        }

        fun value(size: Size) = Default.copy(fontFamily = null)
    }

    val variable by lazy { Default.copy(fontFamily = null) }
    suspend fun suspends(size: Size) = Default.copy(fontFamily = null)
    val function = fun(size: Size) = Default.copy(fontFamily = null)
    val lambda = { size: Size -> Default.copy(fontFamily = null) }
}
