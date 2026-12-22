package w1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalConfiguration
import p1.LocalDensity
import p1.LocalContext
import p1.LocalConfiguration

// Two imports of one name.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun SameNameTwice0() { u(LocalDensity); u(LocalDensity.current); LocalDensity }
@Composable @RemoteComposable fun SameNameTwice1() { u(LocalContext); u(LocalContext.current); LocalContext }
@Composable @RemoteComposable fun SameNameTwice2() { u(LocalConfiguration); u(LocalConfiguration.current); LocalConfiguration }
