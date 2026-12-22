package test.branches

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable

// An `if` without `else` in a branch whose value is used.

@Composable @RemoteComposable fun D(modifier: RemoteModifier) {}
var x = 1
fun <T> id(f: () -> T): T = f()
@Composable @RemoteComposable fun A1(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); false -> { if (f) D(m) } }
@Composable @RemoteComposable fun A2(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); false -> if (f) D(m) }
@Composable @RemoteComposable fun A3(m: RemoteModifier, f: Boolean) = if (f) D(m) else { if (f) D(m) }
@Composable @RemoteComposable fun A4(m: RemoteModifier, f: Boolean) = if (f) D(m) else { if (f) 1 }
@Composable @RemoteComposable fun A5(m: RemoteModifier, f: Boolean) = if (f) { if (f) 1 } else { D(m) }
@Composable @RemoteComposable fun A6(m: RemoteModifier, f: Boolean) = if (f) { when { f -> 1 } } else { D(m) }
@Composable @RemoteComposable fun A7(m: RemoteModifier, f: Boolean) = if (f) { when { f -> D(m) } } else { D(m) }
@Composable @RemoteComposable fun A8(m: RemoteModifier, f: Boolean) = try { if (f) 1 } catch (e: Exception) { D(m) }
@Composable @RemoteComposable fun A9(m: RemoteModifier, f: Boolean) = try { D(m) } catch (e: Exception) { if (f) 1 }
@Composable @RemoteComposable fun A10(m: RemoteModifier, f: Boolean) = if (f) { x = 1 } else { D(m) }
@Composable @RemoteComposable fun A11(m: RemoteModifier, f: Boolean) = if (f) x = 1 else D(m)
@Composable @RemoteComposable fun A12(m: RemoteModifier, f: Boolean) = if (f) { while (f) { } } else D(m)
@Composable @RemoteComposable fun A13(m: RemoteModifier, f: Boolean) = if (f) { } else D(m)
@Composable @RemoteComposable fun A14(m: RemoteModifier, f: Boolean) = if (f) { for (i in 1..2) { } } else D(m)
@Composable @RemoteComposable fun A15(m: RemoteModifier, f: Boolean) = if (f) { val y = 1 } else D(m)
@Composable @RemoteComposable fun A16(m: RemoteModifier, f: Boolean) = if (f) { fun y() = 1 } else D(m)
@Composable @RemoteComposable fun A17(m: RemoteModifier, f: Boolean) = if (f) ; else D(m)
@Composable @RemoteComposable fun A18(m: RemoteModifier, f: Boolean) = id { if (f) { if (f) 1 } else D(m) }
@Composable @RemoteComposable fun A19(m: RemoteModifier, f: Boolean) = id { when (f) { true -> { if (f) 1 }; false -> D(m) } }
@Composable @RemoteComposable fun A20(m: RemoteModifier, f: Boolean) = id { when (f) { true -> { if (f) D(m) }; false -> D(m) } }
@Composable @RemoteComposable fun A21(m: RemoteModifier, f: Boolean) = id { D(m); if (f) return@id; if (f) 1 }
@Composable @RemoteComposable fun A22(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); false -> { if (f) { if (f) 1 } else 2 } }
@Composable @RemoteComposable fun A23(m: RemoteModifier, f: Boolean) = f.let { if (it) D(m) else { if (f) 1 } }
@Composable @RemoteComposable fun A24(m: RemoteModifier, f: Boolean) = f.let { if (it) D(m) else if (f) 1 }
@Composable @RemoteComposable fun A25(m: RemoteModifier, f: Boolean) = f.let { if (it) D(m) else if (f) D(m) }
@Composable @RemoteComposable fun A26(m: RemoteModifier, f: Boolean) = if (f) (if (f) 1) else D(m)
@Composable @RemoteComposable fun A27(m: RemoteModifier, f: Boolean) = (if (f) D(m))
@Composable @RemoteComposable fun A28(m: RemoteModifier, f: Boolean) = null ?: if (f) D(m) else D(m)
@Composable @RemoteComposable fun A29(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); else -> { D(m); if (f) { 1 } else { } } }
@Composable @RemoteComposable fun A30(m: RemoteModifier, f: Boolean) = when (f) { true -> { }; else -> when (f) { true -> { } ; false -> { } } }
