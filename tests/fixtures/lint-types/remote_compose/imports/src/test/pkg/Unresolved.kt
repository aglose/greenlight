package z1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p9.LocalDensity
import p1.Nope.LocalContext
import androidx.compose.ui.platform.*

// Imports that do not resolve.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun Unresolved0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun Unresolved1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun Unresolved2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
