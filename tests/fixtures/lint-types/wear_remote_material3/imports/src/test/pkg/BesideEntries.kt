package wi3

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import w1.En.*
import androidx.wear.compose.material3.*

// Beside an enum's entries of that name, from a star import.

private fun u(vararg a: Any?) {}
@Composable @RemoteComposable fun BesideEntries1(a: Any) { u(LocalContentColor); u(LocalContentColor.current); LocalTextStyle; u(LocalTextStyle.current) }
@Composable @RemoteComposable fun Any.BesideEntries2(a: Any) { if (this is w1.Has) u(LocalContentColor, LocalTextStyle); with(a) { u(LocalContentColor) } }
@Composable @RemoteComposable fun BesideEntries3(a: Any) { do { val LocalContentColor = 1 } while (LocalContentColor == 1) }
@Composable @RemoteComposable fun BesideEntries4(a: Any = LocalTextStyle, b: Any = androidx.wear.compose.material3.LocalTextStyle) { u(androidx.wear.compose.material3.LocalContentColor.current); LocalContentColor.current = 1; (LocalTextStyle) = 1 }
class CBesideEntries { val p: Any @Composable @RemoteComposable get() = LocalContentColor; @Composable @RemoteComposable fun a() = u(LocalTextStyle::class, LocalTextStyle::current) }
