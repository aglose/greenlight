package p4

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.*

// What another file of the package keeps to itself.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun Private20() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun Private21() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun Private22() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
