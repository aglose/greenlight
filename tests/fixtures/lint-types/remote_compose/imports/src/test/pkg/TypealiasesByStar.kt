package s4

import q4.*
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

// A typealias beside what it stands for.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TypealiasesByStar1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasesByStar2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasesByStar3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class CTypealiasesByStar { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
