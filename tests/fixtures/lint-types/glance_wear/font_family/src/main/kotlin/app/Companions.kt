package app.companions

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import app.hidden.Size

@JvmInline
value class InValue(val value: Int) {
    companion object {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }
}

class InPrivate {
    private companion object {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }
}

class InNamed {
    companion object Named {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }
}

enum class InEnum {
    FIRST;

    companion object {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }
}

annotation class InAnnotation {
    companion object {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)
    }
}

private class InPrivateClass<T> {
    companion object {
        @JvmStatic
        fun static() = Default.copy(fontFamily = null)

        @JvmStatic
        var typed: Size = Size(1)
            set(value) {
                Default.copy(fontFamily = null)
                field = value
            }

        @JvmStatic
        var inferred = Size(1)
            set(value) {
                Default.copy(fontFamily = null)
                field = value
            }

        @JvmStatic
        var plain = 1
            set(value) {
                Default.copy(fontFamily = null)
                field = value
            }

        @JvmStatic
        fun outer() {
            view.tag = Default.copy(fontFamily = null)
        }

        lateinit var view: android.view.View
    }
}

object Outer {
    class Nested {
        companion object {
            @JvmStatic
            fun static() = Default.copy(fontFamily = null)
        }
    }
}

class SyntheticSuper @JvmSynthetic constructor(name: String) : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }

    val property = Default.copy(fontFamily = null)
}

class HiddenSuper @Deprecated("", level = DeprecationLevel.HIDDEN) constructor(name: String) : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }
}

class SyntheticDefaults @JvmSynthetic constructor(val name: String = "") : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }

    constructor(size: Int) : this(size.toString())
}

class Overloads {
    @JvmSynthetic
    constructor(style: RemoteTextStyle = Default.copy(fontFamily = null))

    @JvmSynthetic
    @JvmField
    val field = Default.copy(fontFamily = null)

    @JvmSynthetic
    fun function(style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    fun hidden(style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)
}

class HiddenSecondary {
    init {
        Default.copy(fontFamily = null)
    }

    @JvmSynthetic
    constructor(name: String)

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    constructor(size: Int, style: RemoteTextStyle = Default.copy(fontFamily = null))
}

class OneHiddenSecondary {
    init {
        Default.copy(fontFamily = null)
    }

    @JvmSynthetic
    constructor(name: String)

    constructor(size: Int)
}

class HiddenPrimary @JvmSynthetic constructor(name: String) {
    init {
        Default.copy(fontFamily = null)
    }

    constructor() : this("")
}

class HiddenValueDefault @JvmSynthetic constructor(size: Size = Size(1)) {
    init {
        Default.copy(fontFamily = null)
    }
}

class HiddenExplicitTwin @JvmSynthetic constructor(size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }

    constructor() : this(2)
}
