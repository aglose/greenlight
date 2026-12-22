package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

inline val Any.inlined: Any
    @Composable
    @RemoteComposable
    get() = C

@Deprecated("gone", level = DeprecationLevel.HIDDEN)
val hiddenProperty: Any
    @Composable
    @RemoteComposable
    get() = C

val syntheticAccessor: Any
    @JvmSynthetic
    @Composable
    @RemoteComposable
    get() = C

interface PrivateAccessor {
    private val accessor: Any
        @Composable
        @RemoteComposable
        get() = C

    companion object {
        @JvmStatic
        val static: Any
            @Composable
            @RemoteComposable
            get() = C
    }
}

class StaticAccessors {
    companion object {
        @JvmStatic
        val inferred
            @Composable
            @RemoteComposable
            get() = C

        @JvmStatic
        val inferredValueClass
            @Composable
            @RemoteComposable
            get() = if (C == null) 1.dp else 2.dp

        @JvmStatic
        val declaredOnAccessor
            @Composable
            @RemoteComposable
            get(): Dp {
                C.current
                return 1.dp
            }

        @get:JvmStatic
        val siteStatic: Any
            @Composable
            @RemoteComposable
            get() = C

        @JvmStatic
        val Dp.extension: Any
            @Composable
            @RemoteComposable
            get() = C

        @JvmStatic
        inline val <reified T> List<T>.reified: Any
            @Composable
            @RemoteComposable
            get() = C

        @JvmStatic
        @Composable
        @RemoteComposable
        inline fun inlineStatic() = C

        @JvmStatic
        @Composable
        @RemoteComposable
        @JvmSynthetic
        fun syntheticStatic() = C

        @JvmStatic
        @Composable
        @RemoteComposable
        fun <T> genericStatic(a: T, b: List<*>, c: (() -> Unit)?, vararg d: Int) = C

        @JvmStatic
        @Composable
        @RemoteComposable
        fun Any.extensionStatic() {
            object : Shape {
                @Composable
                @RemoteComposable
                fun inside() = C
            }
        }

        @JvmStatic
        @Composable
        fun plainStatic() {
            object : Base(object : Shape {
                @Composable
                @RemoteComposable
                fun inside() = C
            }) {}
        }

        @JvmStatic
        @JvmName("named")
        @Composable
        @RemoteComposable
        fun namedValueClass(size: Dp) = C

        @JvmStatic
        val named: Dp
            @JvmName("namedAccessor")
            @Composable
            @RemoteComposable
            get() = C as Dp

        class InCompanion {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

class DefaultValue(
    val a: Any = object : Shape {
        @Composable
        @RemoteComposable
        fun inside() = C
    },
    b: Any = object : Shape {
        @Composable
        @RemoteComposable
        fun inside() = C
    },
)

class Initializers(a: Any = 1) : Base(object : Shape {
    @Composable
    @RemoteComposable
    fun inside() = C
}) {
    init {
        object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

open class ProtectedConstructor protected constructor(a: Any = 1) {
    init {
        object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

val topLevelLiteral = object : Base(object : Shape {
    @Composable
    @RemoteComposable
    fun inside() = C
}) {}

object NamedObject : Base(object : Shape {
    @Composable
    @RemoteComposable
    fun inside() = C
}) {
    init {
        object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

enum class EnumArguments(a: Any = 1) {
    ONE(object : Shape {
        @Composable
        @RemoteComposable
        fun inside() = C
    }),
    TWO {
        val field: Any = object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }

        @Composable
        @RemoteComposable
        fun member() = C

        init {
            object : Shape {
                @Composable
                @RemoteComposable
                fun inside() = C
            }
        }
    },
    ;

    init {
        object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

sealed class SealedConstructor(a: Any = 1) {
    init {
        object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }
    }
}

interface OverriddenAccessor {
    val value: Any

    fun function(): Any
}

@JvmInline
value class ValueOwner(val x: Any) : OverriddenAccessor {
    override val value: Any
        get() = object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }

    private val own: Any
        get() = object : Shape {
            @Composable
            @RemoteComposable
            fun inside() = C
        }

    override fun function(): Any = object : Shape {
        @Composable
        @RemoteComposable
        fun inside() = C
    }
}
