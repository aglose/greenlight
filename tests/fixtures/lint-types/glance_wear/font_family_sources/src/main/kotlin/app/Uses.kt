package app

import androidx.compose.remote.creation.compose.layout.RemoteText
import androidx.compose.remote.creation.compose.layout.Scope
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.wear.compose.remote.material3.OtherText

fun uses(family: RemoteFontFamily) {
    RemoteText("plain")
    RemoteText("named", fontFamily = family)
    RemoteText("positional", family)
    RemoteText("string", 1, fontFamily = "serif")
    RemoteText("string", 1, fontFamily = "a" + "b")
    RemoteText("string", 1, fontFamily = "${family}b")
    "receiver".RemoteText(fontFamily = family)
    "receiver".RemoteText(family)
    RemoteText(1) { family }
    RemoteText(1, { family })
    RemoteText(1, fontFamily = { family })
    Scope.RemoteText("member", fontFamily = family)
    with(Scope) { RemoteText("member", 1, "x") }
    OtherText("other", fontFamily = family)
    androidx.wear.compose.remote.material3.sub.RemoteText("sub package", fontFamily = family)
    androidx.wear.compose.remote.material3.sub.Scope().RemoteText("sub package", fontFamily = family)
    androidx.wear.compose.remote.material3x.RemoteText("near", fontFamily = family)
    androidx.wear.compose.remote.RemoteText("parent", fontFamily = family)
}

fun styles(family: RemoteFontFamily) {
    RemoteTextStyle("secondary", fontFamily = family)
    RemoteTextStyle("secondary", family)
    RemoteTextStyle.copy(fontFamily = family)
    RemoteTextStyle.Nested.copy(fontFamily = family)
}
