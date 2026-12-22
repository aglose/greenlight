package test.pkg.own3

import androidx.compose.runtime.*
import androidx.compose.runtime.Composable as C
import androidx.navigation.NavController

@Composable fun A(n: NavController) { n.getBackStackEntry("1") }

val b: @Composable (NavController) -> Unit = { it.getBackStackEntry("2") }

class Outer {
    annotation class Composable
    @Composable fun a(n: NavController) { n.getBackStackEntry("3") }
}
