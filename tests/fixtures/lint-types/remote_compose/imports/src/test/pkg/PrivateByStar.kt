package s5

import q5.*
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

// A star import brings in no private class.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun PrivateByStar1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun PrivateByStar2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun PrivateByStar3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CPrivateByStar { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
