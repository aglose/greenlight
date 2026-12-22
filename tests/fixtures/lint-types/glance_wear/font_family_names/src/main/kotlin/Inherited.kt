package b.inherited

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

open class Parent {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?) {
        fun copy(fontFamily: RemoteFontFamily?) = this
    }
}

open class Middle : Parent()

class Child : Middle() {
    fun use() = RemoteTextStyle(fontFamily = null).copy(fontFamily = null)
    val style = RemoteTextStyle(fontFamily = null)

    class Nested {
        val style = RemoteTextStyle(fontFamily = null)
    }

    companion object {
        val style = RemoteTextStyle(fontFamily = null)
    }
}

class CompanionNested {
    val style = RemoteTextStyle(fontFamily = null)

    companion object {
        class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
    }
}

interface Scoped {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

class FromInterface : Scoped {
    val style = RemoteTextStyle(fontFamily = null)
}

class FromInterfaceQualified : Scoped {
    val style = Scoped.RemoteTextStyle(fontFamily = null)
}

object Holder {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)

    val style = RemoteTextStyle(fontFamily = null)
}

val anonymous = object : Parent() {
    val style = RemoteTextStyle(fontFamily = null)
}

fun <T> generic(holder: Parent) = with(holder) { RemoteTextStyle(fontFamily = null) }

class InnerHolder {
    inner class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
    fun use() = RemoteTextStyle(fontFamily = null)
}

fun InnerHolder.inner() = RemoteTextStyle(fontFamily = null)

fun inner(holder: InnerHolder) {
    holder.RemoteTextStyle(fontFamily = null)
    with(holder) { RemoteTextStyle(fontFamily = null) }
}
