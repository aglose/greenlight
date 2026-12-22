package t3

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import q2.RemoteComposable

// Two imports of one name: it stands for neither class.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TwoRemoteComposables1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun TwoRemoteComposables2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TwoRemoteComposables3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CTwoRemoteComposables { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
