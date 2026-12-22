package test.sup

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// The classes and objects nested in a superclass hide a top-level name. Those of an interface or of
// a superclass's companion do not, nor does the companion of an interface.

fun use(vararg any: Any?) {}

open class NestedBase {
    object LocalDensity
    class LocalContext { companion object }
    companion object {
        object LocalConfiguration
    }
}

open class Between : NestedBase()

class FromNested : Between() {
    @Composable
    @RemoteComposable
    fun A() {
        use(LocalDensity)
        use(LocalContext)
        use(LocalConfiguration)
    }
}

interface WithNested {
    object LocalDensity
    companion object {
        val LocalContext = 1
    }
}

class FromInterface : WithNested {
    @Composable
    @RemoteComposable
    fun A() {
        use(LocalDensity)
        use(LocalContext)
        use(LocalConfiguration)
    }
}

open class CompanionSuper {
    open class InCompanion { val LocalDensity = 1 }
    companion object : InCompanion() {
        val String.LocalContext: Int get() = 1
    }
}

class FromCompanionSuper : CompanionSuper() {
    @Composable
    @RemoteComposable
    fun A() {
        use(LocalDensity)
        use(LocalContext)
        with("") { use(LocalContext) }
        object : Any() {
            fun f() = LocalDensity
        }
    }
}

class OwnCompanionSuper {
    companion object : CompanionSuper() {
    }

    @Composable
    @RemoteComposable
    fun A() {
        use(LocalDensity)
        use(LocalContext)
    }
}

@Composable
@RemoteComposable
fun Literal() {
    object : CompanionSuper() {
        val a = LocalDensity
        fun f() = LocalDensity
    }
    class Local : CompanionSuper() {
        val a = LocalDensity
        fun f() = LocalDensity
        class In { fun f() = LocalDensity }
    }
    use(LocalDensity)
}

enum class En {
    A { 
        @Composable
        @RemoteComposable
        fun f() { use(LocalDensity); use(LocalContext) }
    }, LocalDensity;
    companion object { const val LocalContext = 1 }
}

class Args(val LocalDensity: Any = 1, LocalContext: Any = 2) {
    @Composable
    @RemoteComposable
    fun f() { use(LocalDensity); use(LocalContext) }

    val x = object {
        @Composable
        @RemoteComposable
        fun f() { use(LocalDensity); use(LocalContext) }
    }
}

object Self {
    val LocalDensity = 1
    object In {
        @Composable
        @RemoteComposable
        fun f() { use(LocalDensity); use(LocalContext) }
    }
}

private val LocalStuff = LocalDensity

@Composable
@RemoteComposable
fun Dsl() {
    build {
        use(LocalDensity)
        LocalContext
        nested { use(LocalConfiguration) }
    }
    unknownDsl { use(LocalDensity) }
    unknownDsl(LocalContext) { a, b -> use(LocalConfiguration) }
    LocalDensity.unknown(LocalContext)
    unknown.LocalDensity
    unknown().LocalDensity.LocalContext
}

class Dsl2 { val LocalConfiguration = 1; fun nested(f: Dsl2.() -> Unit) {} }
fun build(f: Dsl2.() -> Unit) {}
