package fixture.freshkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect

@Suppress("FreshObjectEffectKey")
@Composable
fun ById() {
    LaunchedEffect(Any()) { }
}

@Suppress("greenlight:FreshObjectEffectKey")
@Composable
fun ByPrefixedId() {
    LaunchedEffect(Any()) { }
}

@Suppress("compose-performance")
@Composable
fun BySet() {
    LaunchedEffect(Any()) { }
}

@Suppress("OpaqueUnitKey")
@Composable
fun NotSuppressed() {
    LaunchedEffect(Any()) { }
}
