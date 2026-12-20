package fixture.freshkey

import android.graphics.Point
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable

data class User(val id: String)
@JvmInline value class Id(val v: Long)
open class Base { override fun equals(other: Any?) = other is Base; override fun hashCode() = 1 }
class Derived : Base()
fun refresh() {}

@Composable
fun Negatives(a: Int, b: Int, id: String, onDone: () -> Unit) {
    LaunchedEffect(listOf(a, b)) { }            // structural List equality
    remember(User(id)) { 1 }                    // data class
    LaunchedEffect(Unit) { }                    // constant
    val token = remember { Any() }
    LaunchedEffect(token) { }                   // remembered identity
    LaunchedEffect({ onDone() }) { }            // lambda: memoized under strong skipping
    LaunchedEffect(::refresh) { }               // function reference: structural equality
    produceState(initialValue = User(id)) { }   // initialValue is not a key
    remember(Point(1, 2)) { 1 }                 // Point overrides equals
    remember(Id(1)) { 1 }                       // value class
    remember(*arrayOf<Any?>(a, b)) { 1 }        // spread: elements are the keys
    rememberSaveable(key = "x") { 1 }           // key: String? is not an input
    @Suppress("DEPRECATION")
    rememberSaveable(inputs = emptyArray(), key = "y") { 1 } // by name to the vararg: spread, no keys
    LaunchedEffect(Derived()) { }               // inherits equals from Base
    LaunchedEffect("lit" + id) { }              // String
    remember(object : Comparator<Int> {         // declares equals
        override fun compare(a: Int, b: Int) = a - b
        override fun equals(other: Any?) = other is Comparator<*>
    }) { 1 }
}

// Not in composition: a key built in a function that is not composable is not this rule's.
fun notComposable(): Any = Any()
