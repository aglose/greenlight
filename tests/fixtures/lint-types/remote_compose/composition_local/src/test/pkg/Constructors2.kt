package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.platform.LocalDensity as D
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// A primary constructor whose parameters all have a default has a second one without parameters,
// which runs the initializers too.
@Composable
@RemoteComposable
fun AllDefaults() {
    class Plain(a: Any = 1) : Base(C) {
        init {
            use(D)
        }
    }

    class NotAll(a: Any = 1, b: Any) : Base(C) {
        init {
            use(D)
        }
    }

    class Private private constructor(a: Any = 1) : Base(C) {
        init {
            use(D)
        }
    }

    class Internal internal constructor(a: Any = 1) : Base(C) {
        init {
            use(D)
        }
    }

    class NoArgument(a: Any = 1) : Base(C) {
        init {
            use(D)
        }

        constructor() : this(2)
    }

    class Overloads @JvmOverloads constructor(a: Any = 1, b: Any = 2) : Base(C) {
        init {
            use(D)
        }
    }

    class Holder1 {
        inner class Inner(a: Any = 1) : Base(C) {
            init {
                use(D)
            }
        }
    }

    abstract class Abstract(a: Any = 1) : Base(C) {
        init {
            use(D)
        }
    }

    class ValueClass(a: Dp = 1.dp) : Base(C) {
        init {
            use(D)
        }
    }

    class ValueClassProperty(val a: Any = C, val b: Dp = 1.dp) : Base(C) {
        init {
            use(D)
        }
    }

    class PrivateProperty(private val a: Any = C)

    class ParameterLambda(val a: () -> Any = { C })

    class Twice(val a: Any = object : Base(C) {})

    class InitTwice(val a: Any = 1) {
        init {
            object : Base(C) {}
        }
    }

    class Secondary2(a: Any = 1) {
        init {
            use(D)
        }

        constructor(a: Int = 1, b: Int = 2) : this(C)
    }

    val literal = object : Base(object : Base(C) {}) {}
}

class Statics {
    companion object {
        @JvmStatic
        val accessor: Any
            @Composable
            @RemoteComposable
            get() = C

        val plainAccessor: Any
            @Composable
            @RemoteComposable
            get() = C

        val staticAccessor: Any
            @JvmStatic
            @Composable
            @RemoteComposable
            get() = C

        @JvmStatic
        @Composable
        @RemoteComposable
        fun ValueClass(size: Dp) {
            use(C)
        }

        @JvmStatic
        @JvmOverloads
        @Composable
        @RemoteComposable
        fun Overloads(a: Int = 1, b: Int = 2) {
            use(C)
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        internal fun Internal() {
            use(C)
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        private fun Private() {
            use(C)
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        inline fun <reified T> Reified() {
            use(C)
        }
    }
}

interface WithCompanion {
    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun Static() {
            use(C)
        }
    }

    @Composable
    @RemoteComposable
    fun ValueClass(size: Dp) {
        use(C)
    }

    @Composable
    @RemoteComposable
    private fun Private() {
        use(C)
    }
}

object StaticAccessor {
    @JvmStatic
    val accessor: Any
        @Composable
        @RemoteComposable
        get() = C

    var both: Any
        @Composable
        @RemoteComposable
        get() = C
        set(value) {
            use(C)
        }
}

@JvmInline
value class Wrapped(val value: Any) {
    @Composable
    @RemoteComposable
    fun Content() {
        use(C)
    }

    val accessor: Any
        @Composable
        @RemoteComposable
        get() = C
}

data class Data(val value: Any) {
    @Composable
    @RemoteComposable
    fun Content() {
        use(C)
    }
}

annotation class WithNested {
    companion object {
        @Composable
        @RemoteComposable
        fun Content() {
            use(C)
        }
    }
}

@Composable
@RemoteComposable
suspend fun Suspending() {
    use(C)
}

@Composable
@RemoteComposable
@Deprecated("gone", level = DeprecationLevel.HIDDEN)
fun Hidden() {
    use(C)
}

@Composable
@RemoteComposable
@JvmSynthetic
fun Synthetic() {
    use(C)
}

@Composable
@RemoteComposable
fun returnsValueClass(): Dp {
    use(C)
    return 1.dp
}

@Composable
@RemoteComposable
private val Dp.extensionAccessor: Any
    get() = C

private val Dp.extensionAccessor2: Any
    @Composable
    @RemoteComposable
    get() = C

@Composable
@RemoteComposable
@JvmName("renamed")
fun Renamed() {
    use(C)
}

@Composable
@RemoteComposable
fun Dp?.NullableValueClass(vararg sizes: Dp) {
    use(C)
}
