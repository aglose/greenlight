package t4

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import q3.Composable

// Two imports of one name: it stands for neither class.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TwoComposables1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun TwoComposables2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TwoComposables3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CTwoComposables { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
