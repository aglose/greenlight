package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.wear.compose.material.LocalContentColor as IMPORT_ALIAS_1_LOCALCONTENTCOLOR
import androidx.wear.compose.material.LocalContentColor as Colored
import androidx.wear.compose.material3.LocalContentColor
import androidx.wear.compose.material3.LocalTextStyle
import androidx.wear.compose.material3.LocalTextStyle as IMPORT_ALIAS_2_LOCALTEXTSTYLE
import androidx.wear.compose.material.LocalTextStyle as IMPORT_ALIAS_4_LOCALTEXTSTYLE

@Composable
@RemoteComposable
fun Remote() {
    LocalContentColor provides 1
    val color = LocalContentColor.current
    val style = LocalTextStyle.current
    val locals = arrayOf(LocalTextStyle, LocalContentColor)
    val reference = LocalContentColor::current
    val type = LocalContentColor::class
}

// Only @RemoteComposable is asked for.
@RemoteComposable
fun notComposable() {
    println(LocalContentColor)
}

@Composable
fun NotRemote() {
    LocalContentColor provides 1
    LocalTextStyle.current
}

@Composable
@RemoteComposable
fun Alias() {
    Colored.current // the name it is used by decides
    IMPORT_ALIAS_1_LOCALCONTENTCOLOR.current
    IMPORT_ALIAS_2_LOCALTEXTSTYLE.current
    IMPORT_ALIAS_4_LOCALTEXTSTYLE.current // a companion
}

@Composable
@RemoteComposable
fun Qualified() {
    androidx.wear.compose.material.LocalContentColor.current
    androidx.wear.compose.material3.LocalTextStyle.current
    androidx.wear.compose.material.LocalTextStyle.current // a companion
    `LocalContentColor`.current
}

@Composable
@RemoteComposable
fun Types(style: LocalTextStyle, any: Any = LocalContentColor) {
    val color: LocalContentColor = LocalContentColor
    val made = IMPORT_ALIAS_4_LOCALTEXTSTYLE() // the class, which greenlight leaves
    val other = any as? LocalTextStyle
    if (any is LocalTextStyle) return
    if (any == LocalTextStyle) return
    val constructor = ::IMPORT_ALIAS_4_LOCALTEXTSTYLE
}

// The nearest method decides, not the ones around it.
@Composable
@RemoteComposable
fun Nested() {
    run { LocalContentColor.current }
    fun local() = LocalContentColor.current

    @RemoteComposable
    fun remote() = LocalContentColor.current
    object : Screen {
        val field = LocalContentColor
        override fun content() {
            LocalContentColor.current
        }

        override fun remote() {
            LocalContentColor.current
        }

        @RemoteComposable
        fun own() {
            LocalContentColor.current
        }
    }
}

interface Screen {
    fun content()

    @RemoteComposable
    fun remote() {
        LocalContentColor.current
    }
}

class Members {
    val field = LocalContentColor

    val getter: Any
        @RemoteComposable
        get() = LocalContentColor

    @get:RemoteComposable
    val siteGetter: Any
        get() = LocalContentColor

    var plain: Any
        get() = LocalContentColor
        @RemoteComposable
        set(value) {
            println(LocalContentColor)
        }

    companion object {
        @JvmStatic
        @RemoteComposable
        fun static() {
            LocalContentColor.current
        }

        @JvmStatic
        @RemoteComposable
        fun valueClass(size: Dp) {
            LocalContentColor.current
        }
    }
}

@Composable
@RemoteComposable
fun Classes() {
    open class Base(any: Any)
    class Local(val a: Any = LocalContentColor) : Base(LocalContentColor) {
        val b = LocalContentColor

        init {
            println(LocalContentColor)
        }
    }
    val literal = object : Base(LocalContentColor) {}
}
