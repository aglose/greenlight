package t9

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

// An import of a name comes before the file's declaration.

interface RemoteModifier
annotation class RemoteComposable
annotation class Composable
val LocalDensity = 1
private fun u(a: Any?) {}
@Composable @RemoteComposable fun OwnDeclarations1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun OwnDeclarations2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun OwnDeclarations3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class COwnDeclarations { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
