package q

import androidx.compose.remote.creation.compose.text.RemoteTextStyle

fun f(any: Any, list: List<Any>) {
    when (any) {
        is Int if RemoteTextStyle(fontFamily = null) == any -> 1
        in list if (RemoteTextStyle(fontFamily = null) == any) -> 1
        is String -> RemoteTextStyle(fontFamily = null)
        else if list.any { RemoteTextStyle(fontFamily = null) == it } -> 2
        else -> 3
    }

    label@ RemoteTextStyle(fontFamily = null)

    ({ RemoteTextStyle(fontFamily = null) })()

    (fun() = RemoteTextStyle(fontFamily = null))()

    (RemoteTextStyle(fontFamily = null)::hashCode)()

    fun g() = { RemoteTextStyle(fontFamily = null) }

    g()()

    list.map { { RemoteTextStyle(fontFamily = null) } }.first()()

    { RemoteTextStyle(fontFamily = null) }()

    (if (any == 1) { { RemoteTextStyle(fontFamily = null) } } else { { 1 } })()

    (g())().copy(fontFamily = null)

    val r = { x: Any -> { x } }(RemoteTextStyle(fontFamily = null))()

    run { { RemoteTextStyle(fontFamily = null) } }()

    list[RemoteTextStyle(fontFamily = null).hashCode()]

    (list as List<() -> Any>)[RemoteTextStyle(fontFamily = null).hashCode()]()

    { { RemoteTextStyle(fontFamily = null) } }()()
}
