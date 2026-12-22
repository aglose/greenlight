package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.wear.compose.material3.LocalContentColor

interface Marked

class Delegate(any: Any) : Marked

open class Super(any: Any)

// What a class of the function runs in its constructor is in a method that is no remote
// composable; what it initializes a property with is not.
@RemoteComposable
fun inClasses() {
    class Parameters(a: Any = LocalContentColor, val b: Any = LocalContentColor)

    class Blocks : Super(LocalContentColor) {
        val a = LocalContentColor
        val b by lazy { LocalContentColor }

        init {
            println(LocalContentColor)
        }

        constructor() : super()

        fun c(a: Any = LocalContentColor) = LocalContentColor

        val d: Any
            get() = LocalContentColor

        @RemoteComposable
        fun remote(a: Any = LocalContentColor) = LocalContentColor
    }

    class Secondary : Super {
        constructor(a: Any = LocalContentColor) : super(LocalContentColor) {
            println(LocalContentColor)
        }
    }

    class By : Marked by Delegate(LocalContentColor)

    val literal = object : Super(LocalContentColor), Marked by Delegate(LocalContentColor) {
        val a = LocalContentColor

        init {
            println(LocalContentColor)
        }
    }

    val nested = object : Super(object : Super(LocalContentColor) {}) {}

    class Twice(val a: Any = object : Super(LocalContentColor) {
        val b = LocalContentColor
    })
}
