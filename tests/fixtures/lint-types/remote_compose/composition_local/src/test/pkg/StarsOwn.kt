package test.star.own

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*
import test.own.LocalDensity

@Composable
@RemoteComposable
fun Star() {
    LocalDensity.current
    LocalContext.current
}
