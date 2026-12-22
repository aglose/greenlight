package s1

import q1.*
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

// Two star imports bring in a `RemoteModifier`.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun ModifiersByStar1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun ModifiersByStar2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun ModifiersByStar3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CModifiersByStar { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
