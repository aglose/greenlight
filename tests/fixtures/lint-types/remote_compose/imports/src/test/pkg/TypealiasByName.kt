package t6

import q4.RemoteModifier as RM
import q4.Composable
import q4.RemoteComposable
import androidx.compose.ui.platform.*

// A typealias under another name.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun TypealiasByName1(m: RM) { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasByName2(a: Int = 1, m: RM = RM): Unit { u(LocalDensity) }
@Composable @RemoteComposable fun TypealiasByName3(m: List<RM>, n: RM?) { LocalDensity }
class CTypealiasByName { @Composable @RemoteComposable fun a(m: RM) { LocalDensity }; val p: Any @Composable @RemoteComposable get() = LocalDensity }
