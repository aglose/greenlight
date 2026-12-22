package test.pkg.own2

import androidx.compose.runtime.*
import androidx.navigation.NavController
import test.pkg.own.Composable
import androidx.compose.runtime.Composable as C

@Composable fun A(n: NavController) { n.getBackStackEntry("1") }

val b: @Composable (NavController) -> Unit = { it.getBackStackEntry("2") }

val c = @Composable { n: NavController -> n.getBackStackEntry("3") }

fun slot(content: @Composable () -> Unit) {}
fun slot2(content: @C () -> Unit) {}

fun d(n: NavController) { slot { n.getBackStackEntry("4") }; slot2 { n.getBackStackEntry("5") } }

@C fun F(n: NavController) { n.getBackStackEntry("6") }
val g: @C (NavController) -> Unit = { it.getBackStackEntry("7") }
val h = @C { n: NavController -> n.getBackStackEntry("8") }
