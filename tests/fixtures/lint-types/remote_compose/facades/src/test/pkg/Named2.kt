@file:JvmName("NamedSame")
@file:JvmSynthetic
@file:OptIn(ExperimentalStdlibApi::class)

package test.multi

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable @RemoteComposable fun a5(m: RemoteModifier) { LocalDensity }
