package u1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import p1.*
import androidx.compose.ui.platform.*

// A property and an object that two star imports bring in: the property wins.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun StarOfValues0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun StarOfValues1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun StarOfValues2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
