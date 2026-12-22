@file:JvmMultifileClass
@file:JvmName("Multi")

package test.multi

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

// UAST has the functions of a multi-file class, and its accessors that are not private, but no field.

interface Sh
@Composable @RemoteComposable fun a(m: RemoteModifier) { LocalDensity }
val b: Any @Composable @RemoteComposable get() = LocalDensity
val c = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
class K { @Composable @RemoteComposable fun a() = LocalDensity }
private val p: Any @Composable @RemoteComposable get() = LocalDensity
@Composable @RemoteComposable private fun pf() = LocalDensity
