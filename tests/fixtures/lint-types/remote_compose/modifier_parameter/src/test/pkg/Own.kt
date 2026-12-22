package test.own

import androidx.compose.remote.creation.compose.modifier.RemoteModifier as Real
import androidx.compose.runtime.Composable

annotation class RemoteComposable

interface RemoteModifier {
    companion object : RemoteModifier
}

@Composable
@RemoteComposable
fun OwnAnnotation(m: Real) {
}

@Composable
@androidx.compose.remote.creation.compose.layout.RemoteComposable
fun OwnModifier(m: RemoteModifier, real: Real = Real) {
}
