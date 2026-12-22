package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.platform.LocalDensity as D

interface Marked

class Delegate(a: Any) : Marked

// The classes of a remote composable, whose constructors UAST has beside the fields and blocks
// they initialize: some of what is written once is met more than once.
@Composable
@RemoteComposable
fun Constructors() {
    class PlainParameter(a: Any = C)

    class ExplicitConstructor constructor(var a: Any = C, b: Any = D)

    class NoConstructor {
        val a = C

        init {
            use(D)
        }
    }

    class Secondary {
        val a = C

        init {
            use(D)
        }

        constructor(a: Any = C) {
            use(D)
        }

        constructor(b: Int) : this(C) {
            use(D)
        }
    }

    class Primary(a: Any) {
        init {
            use(D)
        }

        constructor(b: Int) : this(C) {
            use(D)
        }
    }

    class SecondarySuper : Base {
        init {
            use(D)
        }

        constructor() : super(C)

        constructor(a: Int) : super(D) {
            use(C)
        }
    }

    class SuperCall : Base(C)

    class SuperCallWithParameters(a: Any) : Base(D), Shape

    class By : Marked by Delegate(C)

    val literal = object {
        val a = C

        init {
            use(D)
        }
    }

    val literalWithSuper = object : Base(C), Shape {
        val a = C

        init {
            use(D)
        }

        fun f() = D
    }

    val literalBy = object : Marked by Delegate(C) {
        val lazily by lazy { D }
        var stored: Any = C
            get() = D
            set(value) {
                field = C
            }
    }

    class Nested {
        inner class Deeper {
            val a = C

            init {
                use(D)
            }
        }
    }

    data class Data(val a: Any = C)

    class DefaultInMethod {
        fun f(a: Any = C) = D
    }

    class Late {
        lateinit var a: String
        val b: Any by lazy { C }
        private val c = C
        internal val d: Any
            get() {
                return D
            }
        val e: Any = C
            get() = field
    }
}

class Members {
    @Composable
    @RemoteComposable
    fun InClass() {
        object : Shape {
            init {
                use(C)
            }
        }
    }

    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun InCompanion() {
            object : Base(C) {
                init {
                    use(D)
                }
            }
        }
    }
}
