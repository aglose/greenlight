package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalDensity as ComposeDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView

@Composable
fun Holder(content: @Composable () -> Unit) = content()

@Composable
@RemoteComposable
fun Three() {
    val density = LocalDensity.current // reported
    val context = LocalContext.current // reported
    val config = LocalConfiguration.current // reported
    val direction = LocalLayoutDirection.current // another local: fine
    val view = LocalView.current // fine
}

@Composable
fun NotRemote() {
    val density = LocalDensity.current
    val context = LocalContext.current
    val config = LocalConfiguration.current
}

@RemoteComposable
fun notComposable() {
    val density = LocalDensity
}

fun plain() {
    val density = LocalDensity
}

@Composable
@RemoteComposable
fun Aliased() {
    val density = ComposeDensity.current // reported, with the declared name
}

@Composable
@RemoteComposable
fun Qualified() {
    val density = androidx.compose.ui.platform.LocalDensity.current // reported
    val locals = androidx.compose.ui.platform.LocalContext // reported
}

@Composable
@RemoteComposable
fun NotCurrent() {
    val density = LocalDensity // reported
    CompositionLocalProvider(LocalDensity provides density.current) { } // reported
    CompositionLocalProvider(values = arrayOf(LocalContext provides LocalContext.current)) { } // both
}

@Composable
@RemoteComposable
fun Nested() {
    Holder {
        val density = LocalDensity.current // reported
        Holder { LocalContext.current } // reported
    }
}
