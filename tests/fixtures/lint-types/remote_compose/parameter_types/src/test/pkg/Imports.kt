package test.imports

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*
import test.other.RMod
import test.other.RemoteComposable
import test.other.RemoteModifier as RM

fun use(vararg any: Any?): Any = any
@Composable @RemoteComposable fun Imported(m: RemoteModifier) { use(LocalDensity) }
@Composable @RMod fun Alias(m: RM) { use(LocalDensity) }
@Composable @androidx.compose.remote.creation.compose.layout.RemoteComposable fun Alias2(m: RM) { use(LocalDensity) }
