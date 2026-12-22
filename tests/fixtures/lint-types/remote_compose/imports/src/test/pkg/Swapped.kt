package y3

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity as LocalContext
import androidx.compose.ui.platform.LocalContext as LocalDensity

// Each under the name of the other.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun Swapped0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun Swapped1() { u(LocalContext); u(LocalContext.current); LocalContext }
