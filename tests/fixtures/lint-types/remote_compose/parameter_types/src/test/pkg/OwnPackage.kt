package test.own

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.*

annotation class Composable
typealias RemoteModifier = String
fun use(vararg any: Any?): Any = any
@Composable @RemoteComposable fun OwnComposable(m: RemoteModifier) { use(LocalDensity) }
@androidx.compose.runtime.Composable @RemoteComposable fun OwnMod(m: RemoteModifier) { use(LocalDensity) }
