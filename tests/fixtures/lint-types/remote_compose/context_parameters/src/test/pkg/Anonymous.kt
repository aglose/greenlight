package test.anonymous

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// greenlight's parser does not know the context parameters of an anonymous function, so it leaves
// the file to lint.
@Composable
@RemoteComposable
fun Anonymous(): Any {
    val f = context(LocalDensity: Int) fun() = LocalDensity
    return LocalContext
}
