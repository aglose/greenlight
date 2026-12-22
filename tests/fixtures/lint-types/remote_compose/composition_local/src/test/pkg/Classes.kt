package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// A class in a remote composable: the walk of the function goes into it, and each of its methods
// that is a remote composable is walked by itself as well.
@Composable
@RemoteComposable
fun ObjectInside() {
    val screen = object : Screen {
        val field = LocalDensity

        @Composable
        override fun Abstract(density: androidx.compose.ui.unit.Density) {
            LocalDensity.current
        }

        @Composable
        @RemoteComposable
        override fun NotAnnotated() {
            LocalDensity.current
        }
    }
}

@Composable
fun ObjectInPlain() {
    val screen = object : Screen {
        @Composable
        override fun Abstract(density: androidx.compose.ui.unit.Density) {
            LocalDensity.current
        }

        @Composable
        @RemoteComposable
        override fun NotAnnotated() {
            LocalDensity.current
        }
    }
}

@Composable
@RemoteComposable
fun ClassInside() {
    class Local(val a: Any = LocalContext) {
        val b = LocalContext

        init {
            println(LocalContext)
        }

        fun c() = LocalContext

        @Composable
        @RemoteComposable
        fun D() {
            LocalContext.current
        }

        val e: Any get() = LocalContext
    }
}

class Outer {
    inner class Inner {
        @Composable
        @RemoteComposable
        fun Content() {
            LocalDensity.current
        }
    }

    enum class Kind {
        A {
            @Composable
            @RemoteComposable
            override fun Content() {
                LocalDensity.current
            }
        };

        @Composable
        @RemoteComposable
        abstract fun Content()
    }
}
