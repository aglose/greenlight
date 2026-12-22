package v2

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p2.LocalDensity
import p2.LocalContext
import p2.LocalConfiguration
import androidx.compose.ui.platform.*

// A class without a companion is no value.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun ClassesByName0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun ClassesByName1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun ClassesByName2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
