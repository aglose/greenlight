package z3

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.*

// Private declarations of the file.

private val LocalDensity: Any = 1
private object LocalContext { val current = 1 }
private typealias LocalConfiguration = p1.Ob
private fun u(a: Any?) {}
@Composable @RemoteComposable fun OwnFile0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun OwnFile1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun OwnFile2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
