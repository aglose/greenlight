@file:JvmName("RenamedValues")

package app.values

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import app.hidden.Size
import app.hidden.Size as Aliased
import kotlin.time.Duration

typealias Named = Size

val property: Size = Size(Default.copy(fontFamily = null).hashCode())

private val private: Size = Size(Default.copy(fontFamily = null).hashCode())

val inferred = Size(Default.copy(fontFamily = null).hashCode())

val nullable: Size? = Default.copy(fontFamily = null).let { null }

class Members {
    val property: Size = Size(Default.copy(fontFamily = null).hashCode())
    private var accessors: Size = Size(Default.copy(fontFamily = null).hashCode())
        get() = Size(Default.copy(fontFamily = null).hashCode())

    companion object {
        val property: Size = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        val getter: Size get() = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        val Size.extension get() = Default.copy(fontFamily = null)

        @JvmStatic
        fun result(): Size = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        fun inferred() = Size(Default.copy(fontFamily = null).hashCode())

        @JvmStatic
        fun Size.receiver() = Default.copy(fontFamily = null)

        @JvmStatic
        fun nullable(size: Size?) = Default.copy(fontFamily = null)

        @JvmStatic
        fun list(size: List<Size>) = Default.copy(fontFamily = null)

        @JvmStatic
        fun lambda(size: (Size) -> Size) = Default.copy(fontFamily = null)

        @JvmStatic
        fun vararg(vararg size: Size) = Default.copy(fontFamily = null)

        @JvmStatic
        fun library(duration: Duration) = Default.copy(fontFamily = null)

        @JvmStatic
        fun unsigned(size: UInt) = Default.copy(fontFamily = null)

        @JvmStatic
        fun result(result: Result<Int>) = Default.copy(fontFamily = null)

        @JvmStatic
        fun returned(): Result<Any> = Result.success(Default.copy(fontFamily = null))

        @JvmStatic
        fun alias(size: Named) = Default.copy(fontFamily = null)

        @JvmStatic
        fun importAlias(size: Aliased) = Default.copy(fontFamily = null)

        @JvmStatic
        fun <T : Size> bound(size: T) = Default.copy(fontFamily = null)

        @JvmStatic
        fun <T> parameter(size: T) = Default.copy(fontFamily = null)

        @JvmStatic
        @JvmName("renamed")
        fun renamed(size: Size) = Default.copy(fontFamily = null)

        @JvmStatic
        @JvmSynthetic
        fun synthetic() = Default.copy(fontFamily = null)

        @JvmStatic
        @Deprecated("", level = DeprecationLevel.HIDDEN)
        fun hidden() = Default.copy(fontFamily = null)

        @JvmStatic
        inline fun inline(block: () -> Unit) = Default.copy(fontFamily = null)

        @JvmStatic
        inline fun <reified T> reified() = Default.copy(fontFamily = null)

        @JvmStatic
        suspend fun suspends() = Default.copy(fontFamily = null)

        @JvmStatic
        @JvmOverloads
        fun overloads(style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)

        @JvmStatic
        var accessors: RemoteTextStyle = Default.copy(fontFamily = null)
            get() = field.copy(fontFamily = null)
            private set(value) {
                field = Default.copy(fontFamily = null)
            }

        @JvmStatic
        private val privateGetter get() = Default.copy(fontFamily = null)

        @JvmStatic
        @get:JvmSynthetic
        val syntheticGetter get() = Default.copy(fontFamily = null)

        @get:JvmStatic
        val siteGetter get() = Default.copy(fontFamily = null)

        val annotatedGetter
            @JvmStatic
            get() = Default.copy(fontFamily = null)
    }
}

class NullableDefault(val size: Size? = null) {
    init {
        Default.copy(fontFamily = null)
    }
}

class ListDefault(val size: List<Size> = listOf()) {
    init {
        Default.copy(fontFamily = null)
    }
}

class LibraryDefault(val size: Duration = Duration.ZERO, count: UInt = 1u) {
    init {
        Default.copy(fontFamily = null)
    }
}

class ParameterDefault<T : Any>(val size: T? = null) {
    init {
        Default.copy(fontFamily = null)
    }
}

class SyntheticDefault @JvmSynthetic constructor(val size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }
}

class HiddenDefault @Deprecated("", level = DeprecationLevel.HIDDEN) constructor(val size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }
}

class ProtectedDefault protected constructor(val size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }
}

class ExplicitTwin(val size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }

    constructor() : this(Default.copy(fontFamily = null).hashCode())
}

private class PrivateClass(val size: Int = 1) {
    init {
        Default.copy(fontFamily = null)
    }
}

abstract class AbstractDefault(val size: Int = 1) : Thread(Default.copy(fontFamily = null).toString()) {
    init {
        Default.copy(fontFamily = null)
    }
}

class Outer {
    inner class InnerDefault(val size: Int = 1) {
        init {
            Default.copy(fontFamily = null)
        }
    }
}

enum class EntryCode {
    FIRST {
        private val runnable = object : Runnable {
            init {
                Default.copy(fontFamily = null)
            }

            override fun run() {
                Default.copy(fontFamily = null)
            }
        }

        val getter get() = Default.copy(fontFamily = null)

        fun local() {
            class Local(val size: Int = 1) {
                init {
                    Default.copy(fontFamily = null)
                }
            }
        }
    },
    ;

    companion object {
        init {
            Default.copy(fontFamily = null)
        }
    }
}
