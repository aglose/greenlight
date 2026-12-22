package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.remote.creation.compose.modifier.RemoteModifier as RM
import androidx.compose.remote.creation.compose.modifier.fillMaxWidth
import androidx.compose.runtime.Composable

object TestModifier

@Composable
@RemoteComposable
fun Naming(onClick: () -> Unit, buttonModifier: RemoteModifier = RemoteModifier, elevation: Float = 5f, content: @Composable () -> Unit) {
}

@Composable
@RemoteComposable
fun Type(onClick: () -> Unit, modifier: RemoteModifier.Element, elevation: Float = 5f) {
}

@Composable
@RemoteComposable
fun DefaultValue(onClick: () -> Unit, modifier: RemoteModifier = RemoteModifier.fillMaxWidth(), elevation: Float = 5f) {
}

@Composable
@RemoteComposable
fun Ordering(onClick: () -> Unit, elevation: Float = 5f, modifier: RemoteModifier = RemoteModifier) {
}

@Composable
@RemoteComposable
fun Everything(
    onClick: () -> Unit,
    elevation: Float = 5f,
    buttonModifier: RemoteModifier.Element = own(),
    content: @Composable () -> Unit,
) {
}

@Composable
@RemoteComposable
fun NoDefault(onClick: () -> Unit, elevation: Float = 5f, modifier: RemoteModifier) {
}

@Composable
@RemoteComposable
fun Fine(onClick: () -> Unit, modifier: RemoteModifier = RemoteModifier, elevation: Float = 5f) {
}

@Composable
@RemoteComposable
fun FineWithoutDefault(modifier: RemoteModifier) {
}

@Composable
fun NotRemote(onClick: () -> Unit, elevation: Float = 5f, someModifier: RemoteModifier = RemoteModifier.fillMaxWidth()) {
}

@RemoteComposable
fun notComposable(someModifier: RemoteModifier = RemoteModifier.fillMaxWidth()) {
}

fun neither(someModifier: RemoteModifier = RemoteModifier.fillMaxWidth()) {
}

// The first modifier only.
@Composable
@RemoteComposable
fun Two(modifier: RemoteModifier = RemoteModifier, textModifier: RemoteModifier = RemoteModifier.fillMaxWidth()) {
}

@Composable
@RemoteComposable
fun TwoWrong(iconModifier: RemoteModifier, modifier: RemoteModifier = RemoteModifier) {
}

// The default value is compared as it is written.
@Composable
@RemoteComposable
fun Parenthesized(modifier: RemoteModifier = (RemoteModifier)) {
}

@Composable
@RemoteComposable
fun Companion(modifier: RemoteModifier = RemoteModifier.Companion) {
}

@Composable
@RemoteComposable
fun Qualified(
    modifier: androidx.compose.remote.creation.compose.modifier.RemoteModifier =
        androidx.compose.remote.creation.compose.modifier.RemoteModifier,
) {
}

@Composable
@RemoteComposable
fun Aliased(modifier: RM = RM) {
}

@Composable
@RemoteComposable
fun AliasedType(modifier: RM = RemoteModifier) {
}

@Composable
@RemoteComposable
fun Backticks(`modifier`: `RemoteModifier` = `RemoteModifier`) {
}

@Composable
@RemoteComposable
fun BackticksWrong(`my modifier`: RemoteModifier = RemoteModifier) {
}

@Composable
@RemoteComposable
fun Annotated(modifier: @Suppress("x") RemoteModifier = @Suppress("x") RemoteModifier) {
}

@Composable
@RemoteComposable
fun Constant(modifier: RemoteModifier = DefaultModifier) {
}

val DefaultModifier = RemoteModifier

fun own(): RemoteModifier.Element = TODO()
