package x4

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p5.En.*
import androidx.compose.ui.platform.*

// Entries of an enum, from a star import beside that of the property.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun EntriesByStar0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun EntriesByStar1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun EntriesByStar2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
