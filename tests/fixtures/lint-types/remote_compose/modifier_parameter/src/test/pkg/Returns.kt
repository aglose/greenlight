package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp

typealias Nothingness = Unit

@Composable
@RemoteComposable
fun Declared(m: RemoteModifier): Unit {
}

@Composable
@RemoteComposable
fun DeclaredQualified(m: RemoteModifier): kotlin.Unit {
}

@Composable
@RemoteComposable
fun DeclaredExpression(m: RemoteModifier): Unit = Declared(m)

@Composable
@RemoteComposable
fun Inferred(m: RemoteModifier) = Declared(m)

@Composable
@RemoteComposable
fun InferredUnit(m: RemoteModifier) = Unit

@Composable
@RemoteComposable
fun InferredInt(m: RemoteModifier) = 1

@Composable
@RemoteComposable
fun NullableUnit(m: RemoteModifier): Unit? {
    return null
}

@Composable
@RemoteComposable
fun AliasUnit(m: RemoteModifier): Nothingness {
}

@Composable
@RemoteComposable
fun Never(m: RemoteModifier): Nothing {
    TODO()
}

@Composable
@RemoteComposable
fun Number(m: RemoteModifier): Int {
    return 1
}

@Composable
@RemoteComposable
fun Factory(m: RemoteModifier): RemoteModifier = m

@Composable
@RemoteComposable
suspend fun Suspending(m: RemoteModifier) {
}

@Composable
@RemoteComposable
fun <T> GenericReturn(m: RemoteModifier, t: T): T = t

@Composable
@RemoteComposable
fun InferredTodo(m: RemoteModifier) = TODO()

@Composable
@RemoteComposable
fun InferredRun(m: RemoteModifier) = run { Declared(m) }

@Composable
@RemoteComposable
fun InferredIf(m: RemoteModifier, flag: Boolean) = if (flag) Declared(m) else Unit

@Composable
@RemoteComposable
fun InferredValueClass(m: RemoteModifier, size: Dp) = Declared(m)
