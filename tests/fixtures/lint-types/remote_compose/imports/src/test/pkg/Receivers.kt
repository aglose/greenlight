package z5

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.*

// Extensions, with a receiver for them and without.

class C
context(c: C) val LocalDensity: Any get() = 1
val C.LocalContext: Any get() = 1
val Any.LocalConfiguration: Any get() = 1
private fun u(a: Any?) {}
@Composable @RemoteComposable fun C1() { u(LocalDensity); u(LocalContext); u(LocalConfiguration) }
@Composable @RemoteComposable fun C.C2() { u(LocalDensity); u(LocalContext); u(LocalConfiguration) }
context(c: C) @Composable @RemoteComposable fun C3() { u(LocalDensity); u(LocalContext); u(LocalConfiguration) }
class In { @Composable @RemoteComposable fun C4() { u(LocalDensity); u(LocalContext); u(LocalConfiguration) } }
@Composable @RemoteComposable fun C5() { with(C()) { u(LocalDensity); u(LocalContext); u(LocalConfiguration) } }
