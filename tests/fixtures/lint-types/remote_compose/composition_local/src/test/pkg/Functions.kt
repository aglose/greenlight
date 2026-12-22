package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.layout.RemoteComposable as Remote
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp

annotation class Other

typealias RemoteAlias = RemoteComposable

@Composable
@Remote
fun AliasedAnnotation() {
    LocalDensity.current
}

@Composable
@RemoteAlias
fun TypeAliasedAnnotation() {
    LocalDensity.current
}

@androidx.compose.runtime.Composable
@androidx.compose.remote.creation.compose.layout.RemoteComposable
fun QualifiedAnnotation() {
    LocalDensity.current
}

@[Composable RemoteComposable]
fun ListedAnnotations() {
    LocalDensity.current
}

@Composable
@Other
fun OtherAnnotation() {
    LocalDensity.current
}

@Composable
@RemoteComposable
fun ExpressionBody() = LocalDensity.current

@Composable
@RemoteComposable
fun DefaultValue(density: Density = LocalDensity.current, block: () -> Any = { LocalContext }) {
}

@Composable
@RemoteComposable
fun Inline(size: Dp) {
    LocalDensity.current
}

@Composable
@RemoteComposable
inline fun <reified T> Reified(crossinline content: @Composable () -> T) {
    LocalDensity.current
}

@Composable
@RemoteComposable
private fun Density.Extension() {
    LocalDensity.current
}

@Composable
@RemoteComposable
@JvmOverloads
fun Overloads(a: Int = 1, b: Int = 2) {
    LocalDensity.current
}

val getter: Density
    @Composable
    @RemoteComposable
    get() = LocalDensity.current

@get:Composable
@get:RemoteComposable
val siteGetter: Density
    get() = LocalDensity.current

val composableOnly: Density
    @Composable get() = LocalDensity.current

@RemoteComposable
@Composable
val propertyAnnotated: Density
    get() = LocalDensity.current

val lambda: @Composable @RemoteComposable () -> Unit = { LocalDensity.current }

val annotatedLambda = @Composable @RemoteComposable { LocalDensity.current }

@Composable
fun takesRemote(content: @Composable @RemoteComposable () -> Unit) {
}

@Composable
fun PassesLambda() {
    takesRemote { LocalDensity.current }
}

@Composable
fun LocalFunctionInPlain() {
    @Composable
    @RemoteComposable
    fun local() {
        LocalDensity.current
    }
    local()
}

@Composable
@RemoteComposable
fun LocalFunctionInRemote() {
    @Composable
    fun local(density: Density = LocalDensity.current) {
        LocalContext.current
    }
    local()
}

interface Screen {
    @Composable
    @RemoteComposable
    fun Content() {
        LocalDensity.current
    }

    @Composable
    @RemoteComposable
    fun Abstract(density: Density = LocalDensity.current)

    @Composable
    fun NotAnnotated()
}

class Impl : Screen {
    @Composable
    override fun Content() {
        LocalDensity.current
    }

    @Composable
    @RemoteComposable
    override fun Abstract(density: Density) {
        LocalDensity.current
    }

    @Composable
    @RemoteComposable
    override fun NotAnnotated() {
        LocalDensity.current
    }

    val member: Density
        @Composable
        @RemoteComposable
        get() = LocalDensity.current

    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun Static() {
            LocalDensity.current
        }

        @Composable
        @RemoteComposable
        fun NotStatic() {
            LocalDensity.current
        }
    }
}

object Single {
    @JvmStatic
    @Composable
    @RemoteComposable
    fun Static() {
        LocalDensity.current
    }

    @Composable
    @RemoteComposable
    internal fun Internal() {
        LocalDensity.current
    }
}
