package wi1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.wear.compose.material3.*

// The object by a star import, where a receiver, a local or an assignment may be nearer.

private fun u(vararg a: Any?) {}
@Composable @RemoteComposable fun ByStar1(a: Any) { u(LocalContentColor); u(LocalContentColor.current); LocalTextStyle; u(LocalTextStyle.current) }
@Composable @RemoteComposable fun Any.ByStar2(a: Any) { if (this is w1.Has) u(LocalContentColor, LocalTextStyle); with(a) { u(LocalContentColor) } }
@Composable @RemoteComposable fun ByStar3(a: Any) { do { val LocalContentColor = 1 } while (LocalContentColor == 1) }
@Composable @RemoteComposable fun ByStar4(a: Any = LocalTextStyle, b: Any = androidx.wear.compose.material3.LocalTextStyle) { u(androidx.wear.compose.material3.LocalContentColor.current); LocalContentColor.current = 1; (LocalTextStyle) = 1 }
class CByStar { val p: Any @Composable @RemoteComposable get() = LocalContentColor; @Composable @RemoteComposable fun a() = u(LocalTextStyle::class, LocalTextStyle::current) }
