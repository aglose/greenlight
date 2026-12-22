package t2

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import q1.RemoteModifier

// Two imports of one name: it stands for neither class.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TwoModifiers1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun TwoModifiers2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TwoModifiers3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CTwoModifiers { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
