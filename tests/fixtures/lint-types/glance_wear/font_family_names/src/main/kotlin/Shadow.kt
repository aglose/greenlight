package a.shadow

import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.remote.creation.compose.state.RemoteString
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle as Style
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText

class Screen {
    @Composable
    fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}

    @Composable
    fun Content(family: RemoteFontFamily) {
        RemoteText("member".rs, fontFamily = family)
        RemoteText("member".rs, family)
        RemoteText("library: another parameter".rs, RemoteModifier, fontFamily = family)
        this.RemoteText("member".rs, fontFamily = family)
    }
}

interface TextScope {
    @Composable
    fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?)
}

@Composable
fun TextScope.InScope(family: RemoteFontFamily) {
    RemoteText("scope".rs, fontFamily = family)
}

@Composable
fun With(scope: TextScope, family: RemoteFontFamily) {
    with(scope) { RemoteText("scope".rs, fontFamily = family) }
    scope.apply { RemoteText("scope".rs, fontFamily = family) }
}

@Composable
fun LocalFunction(family: RemoteFontFamily) {
    @Composable
    fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}
    RemoteText("local".rs, fontFamily = family)
    fun RemoteTextStyle(fontFamily: RemoteFontFamily?) = 1
    RemoteTextStyle(fontFamily = family)
}

@Composable
fun BeforeLocal(family: RemoteFontFamily) {
    RemoteText("library".rs, fontFamily = family)
    @Composable
    fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}
}

fun localClass(family: RemoteFontFamily) {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
    RemoteTextStyle(fontFamily = family)
}

class NestedNames(val family: RemoteFontFamily) {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?) {
        fun copy(fontFamily: RemoteFontFamily?) = this
        fun merge(fontFamily: RemoteFontFamily?) = this
    }

    fun use() = RemoteTextStyle(fontFamily = family).copy(fontFamily = family).merge(fontFamily = family)
    fun alias() = Style(fontFamily = family)
}

class Inherits : Base() {
    fun use(family: RemoteFontFamily) = RemoteTextStyle(fontFamily = family)
}

open class Base {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

data class Mine(val fontFamily: RemoteFontFamily?) {
    fun outer(style: RemoteTextStyle) = with(style) {
        copy(fontFamily = null)
        this@Mine.copy(fontFamily = null)
        with(this@Mine) { copy(fontFamily = null) }
    }
}

fun nested(style: RemoteTextStyle, mine: Mine) {
    with(style) { with(mine) { copy(fontFamily = null) } }
    with(mine) { with(style) { copy(fontFamily = null) } }
    with(style) { with(mine) { copy(color = null, fontFamily = null) } }
    with(style) { mine.run { this@with.copy(fontFamily = null) } }
    style.apply { mine.apply { merge(fontFamily = null) } }
}

fun RemoteTextStyle.copy(fontFamily: String) = this

fun Style.merge(fontFamily: Int) = this

fun extensions(style: RemoteTextStyle) {
    style.copy(fontFamily = "serif")
    style.merge(fontFamily = 1)
    style.copy("serif")
}

fun <T : RemoteTextStyle> T.generic() = copy(fontFamily = null)

fun <T> T.where(): RemoteTextStyle where T : RemoteTextStyle = copy(fontFamily = null)

fun <T : RemoteTextStyle?> T.nullable() = this?.copy(fontFamily = null)

class Box<T>(val value: T)

fun boxes(box: Box<RemoteTextStyle>, any: Box<*>, list: List<RemoteTextStyle>, map: Map<String, RemoteTextStyle>) {
    box.value.copy(fontFamily = null)
    (any.value as RemoteTextStyle).copy(fontFamily = null)
    (any.value as? RemoteTextStyle)?.copy(fontFamily = null)
    list.first().copy(fontFamily = null)
    list.map { it.copy(fontFamily = null) }
    map["a"]?.copy(fontFamily = null)
    map.getValue("a").copy(fontFamily = null)
    for ((_, style) in map) style.copy(fontFamily = null)
    list.fold(RemoteTextStyle()) { a, b -> a.merge(b).merge(fontFamily = b.fontFamily) }
    val lambda: RemoteTextStyle.() -> RemoteTextStyle = { copy(fontFamily = null) }
    val lambda2: (RemoteTextStyle) -> RemoteTextStyle = { it.copy(fontFamily = null) }
    val function = RemoteTextStyle::copy
    function(RemoteTextStyle(), null, null, null, null, null, null, null, null, null, null, null, null, null, null)
}

typealias FontStyle = RemoteTextStyle

fun FontStyle.alias() = FontStyle(fontFamily = null).copy(fontFamily = null)

val RemoteText: (fontFamily: RemoteFontFamily?) -> Unit = {}

fun property() {
    RemoteText(null)
    RemoteText.invoke(null)
}

object Factory {
    operator fun invoke(fontFamily: RemoteFontFamily?) = 1
}

fun factory(family: RemoteFontFamily) {
    val RemoteTextStyle = Factory
    RemoteTextStyle(fontFamily = family)
    RemoteTextStyle(family)
}
