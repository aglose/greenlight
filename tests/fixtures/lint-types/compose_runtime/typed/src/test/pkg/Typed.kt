package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

fun sideEffect() {}
fun <T> wrap(block: () -> T): T = block()
fun count(): Int = 1
fun maybe(): Int? = null
fun ratio(): Float = 1f

class Box {
    fun start() {}
    fun size(): Long = 0L
}

@Composable
fun Typed(a: Int, b: Int, xs: List<Int>, box: Box) {
    // Calculations that end in a call of type `Unit`.
    remember(a) { sideEffect() }
    remember { box.start() }
    remember { wrap { sideEffect() } }
    remember { count() }
    remember { wrap { count() } }

    // Values that are no literal: the type the resolver finds.
    val s = remember { mutableStateOf(maybe() ?: a) }
    val t = remember { mutableStateOf(maybe()) }
    var u by remember { mutableStateOf((a downTo b).firstOrNull { it > 0 } ?: b) }
    val v = remember { mutableStateOf(count()) }
    val w = remember { mutableStateOf(box.size()) }
    val x = remember { mutableStateOf(ratio()) }
    val y: MutableState<Number> = remember { mutableStateOf(count()) }
    val z = remember { mutableStateOf(xs.firstOrNull() ?: 0) }
    val r = remember { mutableStateOf((0 until a step 2).last) }
    u = 1
    println("$s $t $u $v $w $x $y $z $r")
}
