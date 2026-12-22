package test.scopes

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// What a class around a name declares, or its superclass's companion, comes before the top level.

fun use(vararg any: Any?) {}

open class CompanionBase {
    companion object {
        val LocalDensity = 1
    }
}

class FromSuperCompanion : CompanionBase() {
    @Composable
    @RemoteComposable
    fun A() {
        use(LocalDensity)
        use(LocalContext)
    }

    class Nested {
        @Composable
        @RemoteComposable
        fun B() {
            use(LocalDensity)
            use(LocalContext)
        }
    }
}

class OuterCompanion {
    companion object {
        val LocalContext = 1
    }

    class Nested {
        @Composable
        @RemoteComposable
        fun B() {
            use(LocalDensity)
            use(LocalContext)
        }
    }

    inner class Inner {
        @Composable
        @RemoteComposable
        fun B() {
            use(LocalContext)
        }
    }
}

enum class Kinds {
    LocalDensity, Other;

    @Composable
    @RemoteComposable
    fun InEnum() {
        use(LocalDensity)
        use(LocalContext)
    }
}

class NestedObject {
    object LocalDensity
    class LocalContext
    interface LocalConfiguration

    @Composable
    @RemoteComposable
    fun InNested() {
        use(LocalDensity)
        use(LocalContext)
        use(LocalConfiguration)
    }
}

class NestedWithCompanion {
    class LocalContext {
        companion object
    }

    @Composable
    @RemoteComposable
    fun InNested() {
        use(LocalContext)
    }
}

@Composable
@RemoteComposable
fun Later() {
    use(LocalDensity)
    val LocalDensity = LocalDensity
    use(LocalDensity)
    run {
        val LocalContext = 1
        use(LocalContext)
    }
    use(LocalContext)
}

@Composable
@RemoteComposable
fun Destructured(p: Pair<Int, Int>) {
    val (LocalDensity, LocalContext) = p
    use(LocalDensity, LocalContext, LocalConfiguration)
}

@Composable
@RemoteComposable
fun Loops(p: List<Pair<Int, Int>>) {
    for (LocalDensity in listOf(1)) use(LocalDensity)
    for ((LocalDensity, LocalContext) in p) use(LocalDensity, LocalContext)
    p.forEach { (LocalDensity, b) -> use(LocalDensity, LocalContext) }
    when (val LocalDensity = p) {
        else -> use(LocalDensity)
    }
    try {
        use(LocalDensity)
    } catch (LocalDensity: Exception) {
        use(LocalDensity)
    }
    val f = fun(LocalDensity: Int) { use(LocalDensity) }
    val g = fun(LocalDensity: Int) = LocalDensity
    fun local(LocalContext: Int, b: Any = LocalContext) = use(LocalContext)
    use(LocalDensity, LocalContext)
    object {
        val LocalContext = 1
        fun f() = LocalContext
        fun g() = LocalDensity
    }
    if (p is List<*>) {
        val LocalConfiguration = 1
        use(LocalConfiguration)
    } else use(LocalConfiguration)
    var LocalConfiguration: Any? = null
    LocalConfiguration = 2
    use(LocalConfiguration)
}

@Composable
@RemoteComposable
fun <LocalDensity> TypeParameter(a: LocalDensity) {
    use(LocalDensity)
    val x: LocalDensity = a
    use(a as LocalDensity)
}

@Composable
@RemoteComposable
fun Labels() {
    listOf(1).forEach LocalDensity@{
        if (it == 1) return@LocalDensity
        use(LocalDensity)
    }
    LocalContext@ for (i in 1..2) {
        if (i == 1) continue@LocalContext else break@LocalContext
    }
}

infix fun Int.LocalDensity(b: Int) = b

@Composable
@RemoteComposable
fun Infix() {
    1 LocalDensity 2
    1.LocalDensity(2)
    use((1).LocalDensity(3))
}

@Composable
@RemoteComposable
fun QualifiedShadow(androidx: Holder) {
    use(androidx.compose.ui.platform.LocalDensity)
}

@Composable
@RemoteComposable
fun QualifiedFine() {
    use(androidx.compose.ui.platform.LocalDensity)
    use(androidx . compose . ui . platform . LocalDensity . current)
    use(androidx.compose.ui.platform
        .LocalContext
        .current)
}

class Holder { val compose = Compose() }
class Compose { val ui = Ui() }
class Ui { val platform = Platform() }
class Platform { val LocalDensity = 1 }
