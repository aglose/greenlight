package q3

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

// The file's package comes before a star import.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun OwnComposable1(m: RemoteModifier) { u(LocalDensity) }
@Composable @RemoteComposable fun OwnComposable2(a: Int = 1, m: RemoteModifier = RemoteModifier): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun OwnComposable3(m: List<RemoteModifier>, n: RemoteModifier?) { LocalDensity }
class COwnComposable { @Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
