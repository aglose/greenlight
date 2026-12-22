package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp

interface Screen {
    @Composable
    @RemoteComposable
    fun Abstract(m: RemoteModifier)

    @Composable
    @RemoteComposable
    fun WithBody(m: RemoteModifier) {
    }

    @Composable
    @RemoteComposable
    fun Expression(m: RemoteModifier) = Unit
}

abstract class Base {
    @Composable
    @RemoteComposable
    abstract fun Abstract(m: RemoteModifier)

    @Composable
    @RemoteComposable
    protected open fun Open(m: RemoteModifier) {
    }
}

class Impl : Base(), Screen {
    @Composable
    @RemoteComposable
    override fun Abstract(m: RemoteModifier) {
    }

    @Composable
    override fun WithBody(m: RemoteModifier) {
    }

    @Composable
    @RemoteComposable
    override fun Open(m: RemoteModifier) {
    }

    @Composable
    @RemoteComposable
    internal fun Internal(m: RemoteModifier) {
    }

    @Composable
    @RemoteComposable
    private fun Private(m: RemoteModifier) {
    }

    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun Static(m: RemoteModifier) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun StaticValueClass(m: RemoteModifier, size: Dp) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        inline fun <reified T> StaticReified(m: RemoteModifier) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun StaticUnsigned(m: RemoteModifier, size: UInt?) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun StaticResult(m: RemoteModifier, size: Result<Int>) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun StaticList(m: RemoteModifier, sizes: List<Dp>, vararg more: Dp) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun Dp.StaticExtension(m: RemoteModifier) {
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun StaticOwn(m: RemoteModifier, own: OwnValue) {
        }

        @JvmStatic
        @JvmName("staticNamed")
        @Composable
        @RemoteComposable
        fun StaticNamed(m: RemoteModifier, own: OwnValue) {
        }

        @Composable
        @RemoteComposable
        fun NotStatic(m: RemoteModifier) {
        }
    }
}

@JvmInline
value class OwnValue(val value: Int) {
    @Composable
    @RemoteComposable
    fun Content(m: RemoteModifier) {
    }
}

object Single {
    @JvmStatic
    @Composable
    @RemoteComposable
    fun Static(m: RemoteModifier) {
    }
}

@Composable
@RemoteComposable
@JvmOverloads
fun Overloads(a: Int = 1, m: RemoteModifier = RemoteModifier, b: Int = 1) {
}

@Composable
@RemoteComposable
inline fun <reified T> Reified(m: RemoteModifier, content: @Composable (T) -> Unit) {
}

@Composable
@RemoteComposable
private fun Private(m: RemoteModifier) {
}

@Deprecated("gone", level = DeprecationLevel.HIDDEN)
@Composable
@RemoteComposable
fun Hidden(m: RemoteModifier) {
}

@Composable
@RemoteComposable
@JvmName("renamed")
fun Renamed(m: RemoteModifier) {
}

@Composable
@RemoteComposable
@JvmSynthetic
fun Synthetic(m: RemoteModifier) {
}

@Composable
@RemoteComposable
external fun External(m: RemoteModifier)

@Composable
@RemoteComposable
operator fun OwnValue.invoke(m: RemoteModifier) {
}

// A local function is no method to UAST; a method of a local class is.
fun outer() {
    @Composable
    @RemoteComposable
    fun local(m: RemoteModifier) {
    }

    class Local {
        @Composable
        @RemoteComposable
        fun Method(m: RemoteModifier) {
        }
    }

    val literal = object {
        @Composable
        @RemoteComposable
        fun Method(m: RemoteModifier) {
        }
    }

    val function = @Composable @RemoteComposable fun(m: RemoteModifier) {
    }
}

enum class Kind {
    A {
        @Composable
        @RemoteComposable
        override fun Method(m: RemoteModifier) {
        }
    };

    @Composable
    @RemoteComposable
    abstract fun Method(m: RemoteModifier)
}
