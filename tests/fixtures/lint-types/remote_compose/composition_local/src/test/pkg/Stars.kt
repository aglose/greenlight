package test.star

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

@Composable
@RemoteComposable
fun Star() {
    LocalDensity.current
    LocalContext.current
    LocalConfiguration.current
}
