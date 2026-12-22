package x6

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p5.En.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalConfiguration

// Entries of an enum, from a star import: the import of the name wins.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun EntriesByStar20() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun EntriesByStar21() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun EntriesByStar22() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
