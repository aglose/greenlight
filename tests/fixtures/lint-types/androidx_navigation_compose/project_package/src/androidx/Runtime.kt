package androidx.compose.runtime

import androidx.navigation.NavBackStackEntry

fun <T> remember(tag: Char, entry: NavBackStackEntry, calculation: () -> T): T = calculation()

fun <T> remember(tag: Char, calculation: () -> T): T = calculation()

inline fun <T> remember(tag: Byte, calculation: () -> T): T = calculation()

@Composable
fun <T> remember(tag: Long, entry: NavBackStackEntry, calculation: @Composable () -> T): T = calculation()

@Composable
fun <T> remember(tag: Long, calculation: @Composable () -> T): T = calculation()

class Rememberer {
    fun <T> remember(calculation: () -> T): T = calculation()
}
