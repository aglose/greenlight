@file:JvmName("NamedSame")

package test.multi

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable @RemoteComposable fun a4(m: RemoteModifier) { LocalDensity }
