package y1

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity as Q
import p1.LocalDensity as Q
import androidx.compose.ui.platform.LocalContext as R
import p1.LocalContext as R
import androidx.compose.ui.platform.LocalConfiguration as T
import p1.LocalConfiguration as T

// Two things under one other name.

private fun u(a: Any?) {}
@Composable @RemoteComposable fun Aliases0() { u(Q); u(Q.current); Q }
@Composable @RemoteComposable fun Aliases1() { u(R); u(R.current); R }
@Composable @RemoteComposable fun Aliases2() { u(T); u(T.current); T }
