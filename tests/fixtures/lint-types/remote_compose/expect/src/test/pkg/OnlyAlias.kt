package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable
@RemoteComposable
expect fun WithAlias(m: RemoteModifier, density: Any = LocalDensity)

typealias Facade = Int
