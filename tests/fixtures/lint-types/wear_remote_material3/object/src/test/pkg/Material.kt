package androidx.wear.compose.material

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable

object LocalContentColor {
    val current: Int = 1

    infix fun provides(value: Any): Any = value
}

// A name that means a class means its companion, which is not called so.
class LocalTextStyle {
    companion object {
        val current: Int = 1
    }
}

@Composable
@RemoteComposable
fun InPackage(any: Any) {
    LocalContentColor.current
    LocalTextStyle.current
}

// What else is called so in a file of this package is reported as well: greenlight leaves these.
@Composable
@RemoteComposable
fun Parameter(LocalContentColor: Any) {
    println(LocalContentColor)
    val LocalTextStyle = 1
    println(LocalTextStyle)
    listOf(1).forEach { LocalTextStyle -> println(LocalTextStyle) }
}

class Holds {
    private val LocalContentColor = 1
    val LocalTextStyle = 1

    @Composable
    @RemoteComposable
    fun Members() {
        println(LocalContentColor)
        println(LocalTextStyle)
    }
}
