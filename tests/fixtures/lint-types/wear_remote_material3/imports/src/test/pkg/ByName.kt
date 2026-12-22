package wi2

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.wear.compose.material3.LocalContentColor
import androidx.wear.compose.material3.LocalTextStyle

// The object imported by name.

private fun u(vararg a: Any?) {}
@Composable @RemoteComposable fun ByName1(a: Any) { u(LocalContentColor); u(LocalContentColor.current); LocalTextStyle; u(LocalTextStyle.current) }
@Composable @RemoteComposable fun Any.ByName2(a: Any) { if (this is w1.Has) u(LocalContentColor, LocalTextStyle); with(a) { u(LocalContentColor) } }
@Composable @RemoteComposable fun ByName3(a: Any) { do { val LocalContentColor = 1 } while (LocalContentColor == 1) }
@Composable @RemoteComposable fun ByName4(a: Any = LocalTextStyle, b: Any = androidx.wear.compose.material3.LocalTextStyle) { u(androidx.wear.compose.material3.LocalContentColor.current); LocalContentColor.current = 1; (LocalTextStyle) = 1 }
class CByName { val p: Any @Composable @RemoteComposable get() = LocalContentColor; @Composable @RemoteComposable fun a() = u(LocalTextStyle::class, LocalTextStyle::current) }
