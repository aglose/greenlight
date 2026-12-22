package test.pkg

import android.annotation.SuppressLint
import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable
@RemoteComposable
@SuppressLint("RemoteCompositionLocalUsage")
fun SuppressedFunction() {
    LocalDensity.current
}

@Composable
@RemoteComposable
fun SuppressedLine() {
    //noinspection RemoteCompositionLocalUsage
    LocalDensity.current
    @Suppress("RemoteCompositionLocalUsage")
    val density = LocalDensity.current
    LocalDensity.current // reported
}
