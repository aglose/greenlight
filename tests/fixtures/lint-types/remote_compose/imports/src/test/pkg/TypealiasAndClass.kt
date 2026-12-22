package t1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import q4.RemoteModifier
import q4.RemoteComposable
import q4.Composable

// Two imports of one name, for the same class.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TypealiasAndClass1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasAndClass2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasAndClass3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CTypealiasAndClass { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
