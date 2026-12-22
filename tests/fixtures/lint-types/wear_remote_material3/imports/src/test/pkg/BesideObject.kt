package wi4

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import w1.*
import androidx.wear.compose.material3.*

// Beside another object of that name, from a star import: it means neither.

private fun u(vararg a: Any?) {}
@Composable @RemoteComposable fun BesideObject1(a: Any) { u(LocalContentColor); u(LocalContentColor.current); LocalTextStyle; u(LocalTextStyle.current) }
@Composable @RemoteComposable fun Any.BesideObject2(a: Any) { if (this is w1.Has) u(LocalContentColor, LocalTextStyle); with(a) { u(LocalContentColor) } }
@Composable @RemoteComposable fun BesideObject3(a: Any) { do { val LocalContentColor = 1 } while (LocalContentColor == 1) }
@Composable @RemoteComposable fun BesideObject4(a: Any = LocalTextStyle, b: Any = androidx.wear.compose.material3.LocalTextStyle) { u(androidx.wear.compose.material3.LocalContentColor.current); LocalContentColor.current = 1; (LocalTextStyle) = 1 }
class CBesideObject { val p: Any @Composable @RemoteComposable get() = LocalContentColor; @Composable @RemoteComposable fun a() = u(LocalTextStyle::class, LocalTextStyle::current) }
