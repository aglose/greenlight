package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import org.unknown.Gone

@Target(AnnotationTarget.FUNCTION, AnnotationTarget.VALUE_PARAMETER, AnnotationTarget.TYPE, AnnotationTarget.TYPE_PARAMETER)
annotation class Mark(val a: Any = 1)

// lint reads the arguments of the annotations that resolve, but not of those on types. greenlight
// leaves them all: a name of these is no constant.
@Mark(LocalDensity)
@Composable
@RemoteComposable
fun Resolved(@Mark(LocalDensity) a: Any) {
}

@Gone(LocalDensity)
@Composable
@RemoteComposable
fun Unresolved(@Gone(LocalDensity) a: Any) {
    @Gone(LocalDensity) println(LocalDensity)
}

@Mark(b = LocalDensity)
@Composable
@RemoteComposable
fun <@Mark(LocalDensity) T> OnTypes(a: @Mark(LocalDensity) T, b: List<@Mark(LocalDensity) Any>): @Mark(LocalDensity) Any = 1
