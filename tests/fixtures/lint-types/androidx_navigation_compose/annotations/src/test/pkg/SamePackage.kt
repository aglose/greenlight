package test.pkg.own

import androidx.compose.runtime.*
import androidx.navigation.NavController

@Target(AnnotationTarget.FUNCTION, AnnotationTarget.TYPE, AnnotationTarget.PROPERTY_GETTER, AnnotationTarget.EXPRESSION)
@Retention(AnnotationRetention.SOURCE)
annotation class Composable

@Composable fun A(n: NavController) { n.getBackStackEntry("1") }

val b: @Composable (NavController) -> Unit = { it.getBackStackEntry("2") }

val c = @Composable { n: NavController -> n.getBackStackEntry("3") }

fun slot(content: @Composable () -> Unit) {}

fun d(n: NavController) { slot { n.getBackStackEntry("4") } }

val NavController.e @Composable get() = getBackStackEntry("5")

@androidx.compose.runtime.Composable fun F(n: NavController) { n.getBackStackEntry("6"); slot { n.getBackStackEntry("7") } }

val g: (@Composable (NavController) -> Unit)? = { it.getBackStackEntry("8") }
