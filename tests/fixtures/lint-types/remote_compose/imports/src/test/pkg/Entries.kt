package x3

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p5.En.LocalDensity
import p5.En.LocalContext
import p5.En.Companion.LocalConfiguration
import androidx.compose.ui.platform.*

// Entries of an enum, imported by name.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun Entries0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun Entries1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun Entries2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
