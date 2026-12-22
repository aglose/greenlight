package test.pkg

import android.annotation.SuppressLint
import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.layout.RemoteComposable as Remote
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable

typealias RemoteAlias = RemoteComposable

@Composable
@Remote
fun AliasedAnnotation(
    // a comment
    /* another */ m: RemoteModifier,
) {
}

@Composable
@RemoteAlias
fun TypeAliasedAnnotation(/* before */ m /* after */ : /* type */ RemoteModifier) {
}

@[Composable RemoteComposable]
fun ListedAnnotations(@Suppress("x") m: RemoteModifier) {
}

@androidx.compose.runtime.Composable
@androidx.compose.remote.creation.compose.layout.RemoteComposable
fun QualifiedAnnotations(
    @Suppress("x")
    noinline m: RemoteModifier,
) {
}

@Composable
@RemoteComposable
fun SuppressedParameter(@SuppressLint("RemoteModifierParameter") m: RemoteModifier) {
}

@Composable
@RemoteComposable
@Suppress("RemoteModifierParameter")
fun SuppressedFunction(m: RemoteModifier) {
}

@Composable
@RemoteComposable
fun CommentedDefaults(
    modifier: RemoteModifier = /* the default */ RemoteModifier,
    m: RemoteModifier = RemoteModifier,
) {
}
