package p

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember

@Composable
fun Positive(): Int = remember(Unit) { 42 }

@Composable
fun Negative(key: Int): Int {
    val a = remember { 1 }
    val b = remember(key) { key + 1 }
    val c = remember(Unit, key) { key + 2 }
    return a + b + c
}
