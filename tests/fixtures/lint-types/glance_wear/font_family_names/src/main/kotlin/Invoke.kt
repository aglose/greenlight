package r.invoke

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText
import ext.Factory

operator fun RemoteTextStyle.Companion.invoke(fontFamily: String) = RemoteTextStyle()
operator fun RemoteTextStyle.Companion.invoke(fontFamily: Int, size: Int) = RemoteTextStyle()

fun companion(name: String, family: RemoteFontFamily) {
    RemoteTextStyle(fontFamily = "serif")
    RemoteTextStyle(fontFamily = name)
    RemoteTextStyle(fontFamily = 1, size = 2)
    RemoteTextStyle(fontFamily = family)
}

class Props(val RemoteTextStyle: Factory, val RemoteText: Factory, val copy: Factory, val merge: Factory) {
    fun use(family: RemoteFontFamily?) {
        RemoteTextStyle(fontFamily = family)
        RemoteText(fontFamily = family)
        copy(fontFamily = family)
        merge(fontFamily = family)
        RemoteTextStyle(family)
    }
}

fun props(props: Props, style: RemoteTextStyle, family: RemoteFontFamily?) {
    with(props) { RemoteTextStyle(fontFamily = family) }
    with(props) { with(style) { copy(fontFamily = family) } }
    with(style) { with(props) { copy(fontFamily = family) } }
    with(style) { with(props) { merge(fontFamily = family) } }
    props.copy(fontFamily = family)
    props.RemoteTextStyle(fontFamily = family)
    props.run { RemoteText(fontFamily = family) }
}

fun RemoteTextStyle.outer(props: Props, family: RemoteFontFamily?) {
    val copy = Factory()
    copy(fontFamily = family)
    this.copy(fontFamily = family)
    props.apply { merge(fontFamily = family) }
    fun merge(fontFamily: RemoteFontFamily?) = 1
    merge(fontFamily = family)
    run { merge(fontFamily = family) }
}

fun RemoteTextStyle.parameter(copy: Factory, merge: (RemoteFontFamily?) -> Unit, family: RemoteFontFamily?) {
    copy(fontFamily = family)
    merge(family)
    run { copy(fontFamily = family) }
    run { copy(null, null, null, null, family) }
}

fun loop(factories: List<Factory>, style: RemoteTextStyle) = style.apply {
    for (copy in factories) copy(fontFamily = null)
    factories.forEach { copy -> copy(fontFamily = null) }
    factories.map { it to it }.forEach { (copy, merge) -> copy(fontFamily = null); merge(fontFamily = null) }
    when (val copy = factories[0]) { else -> copy(fontFamily = null) }
    val (copy) = factories
    copy(fontFamily = null)
}

val Factory.copy: Factory get() = this
val String.merge: Factory get() = Factory()

fun extensionProperties(factory: Factory, style: RemoteTextStyle) {
    factory.copy(fontFamily = null)
    factory.run { copy(fontFamily = null) }
    "".run { merge(fontFamily = null) }
    style.run { "".run { merge(fontFamily = null) } }
    style.run { "".merge(fontFamily = null) }
    "".run { style.run { merge(fontFamily = null) } }
}
