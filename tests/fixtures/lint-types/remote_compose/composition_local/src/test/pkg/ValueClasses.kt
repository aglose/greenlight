package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// The JVM name of a member whose type is a value class is mangled, and Java sees no such method.
val topLevel: Dp
    @Composable
    @RemoteComposable
    get() {
        use(C)
        return 1.dp
    }

val topLevelInferred
    @Composable
    @RemoteComposable
    get() = if (C == null) 1.dp else 2.dp

val Dp.extension: Int
    @Composable
    @RemoteComposable
    get() {
        use(C)
        return 1
    }

@get:JvmName("named")
val Dp.namedExtension: Int
    @Composable
    @RemoteComposable
    get() {
        use(C)
        return 1
    }

val <T> List<T>.generic: T
    @Composable
    @RemoteComposable
    get() {
        use(C)
        return first()
    }

inline val <reified T> List<T>.reified: Any
    @Composable
    @RemoteComposable
    get() = C

open class ValueMembers {
    open val member: Dp
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }

    val nullable: Dp?
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return null
        }

    private val hidden: Dp
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }

    val memberInferred
        @Composable
        @RemoteComposable
        get() = if (C == null) 1.dp else 2.dp

    val list: List<Dp>
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return listOf()
        }

    val Dp.extension: Int
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1
        }

    val unsigned: UInt
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1u
        }

    internal val internal: Any
        @Composable
        @RemoteComposable
        get() = C

    @Composable
    @RemoteComposable
    fun returnsValueClass(): Dp {
        use(C)
        return 1.dp
    }

    @Composable
    @RemoteComposable
    fun Generic(list: List<Dp>, function: (Dp) -> Unit) {
        use(C)
    }

    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun returnsValueClassStatic(): Dp {
            use(C)
            return 1.dp
        }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun returnsInferredStatic() = if (C == null) 1.dp else 2.dp

        @JvmStatic
        val static: Dp
            @Composable
            @RemoteComposable
            get() {
                use(C)
                return 1.dp
            }

        val notStatic: Dp
            @Composable
            @RemoteComposable
            get() {
                use(C)
                return 1.dp
            }

        @JvmStatic
        @Composable
        @RemoteComposable
        fun genericStatic(list: List<Dp>, function: (Dp) -> Unit) {
            use(C)
        }
    }
}

object ValueObject {
    val member: Dp
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }
}

interface ValueInterface {
    val member: Dp
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }

    val ordinary: Any
        @Composable
        @RemoteComposable
        get() = C

    @Composable
    @RemoteComposable
    fun returnsValueClass(): Dp {
        use(C)
        return 1.dp
    }
}

interface HasValue {
    val value: Any
        @Composable
        @RemoteComposable
        get
}

@JvmInline
value class OverridingValue(val x: Int) : HasValue {
    override val value: Any
        @Composable
        @RemoteComposable
        get() = C

    companion object {
        val inCompanion: Any
            @Composable
            @RemoteComposable
            get() = C
    }
}

annotation class AnnotationClass

enum class ValueEnum {
    ONE;

    val member: Dp
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }

    val ordinary: Any
        @Composable
        @RemoteComposable
        get() = C
}

@Composable
@RemoteComposable
fun LocalValueClass() {
    val literal = object {
        val member: Dp
            get() {
                use(C)
                return 1.dp
            }
        val other: Any
            get() = C

        fun returnsValueClass(size: Dp): Dp {
            use(C)
            return 1.dp
        }

        inline fun <reified T> reifiedMember() = C
    }
}

private val privateTopLevel: Any
    @Composable
    @RemoteComposable
    get() = C

private val privateTopLevelValue: Dp
    @Composable
    @RemoteComposable
    get() {
        use(C)
        return 1.dp
    }

internal val internalTopLevel: Any
    @Composable
    @RemoteComposable
    get() = C

class PrivateMembers {
    private val member: Any
        @Composable
        @RemoteComposable
        get() = C
}

@Suppress("INAPPLICABLE_JVM_NAME")
class NamedMembers {
    val member: Dp
        @JvmName("named")
        @Composable
        @RemoteComposable
        get() {
            use(C)
            return 1.dp
        }
}
