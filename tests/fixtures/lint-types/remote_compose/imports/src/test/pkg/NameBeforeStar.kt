package v1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalConfiguration
import p1.*

// An import of a name before what a star brings in.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun NameBeforeStar0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun NameBeforeStar1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun NameBeforeStar2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
