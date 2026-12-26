package test

import androidx.compose.runtime.Composable
import androidx.lifecycle.Lifecycle as Life
class Local(val currentState: Int)
@Composable fun read(life: Life, other: Local) {
    println(life.currentState)
    println(other.currentState)
}
fun outside(life: Life) = life.currentState
