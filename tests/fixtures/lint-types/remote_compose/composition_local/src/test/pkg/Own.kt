package test.own

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf

val LocalDensity = staticCompositionLocalOf { 1f }
val LocalContext = staticCompositionLocalOf { 1f }

@Composable
@RemoteComposable
fun Own() {
    LocalDensity.current
    LocalContext.current
}
