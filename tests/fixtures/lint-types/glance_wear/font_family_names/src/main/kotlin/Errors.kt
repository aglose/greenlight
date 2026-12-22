package r.errors

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText
import generated.Missing
import generated.missingFont

@Composable
fun Content(family: RemoteFontFamily?, style: RemoteTextStyle, missing: Missing) {
    RemoteText(missing.text, fontFamily = family)
    RemoteText(Missing.text.rs, fontFamily = family)
    RemoteText("a".rs, fontFamily = missing.font)
    RemoteText("a".rs, fontFamily = missingFont)
    RemoteText("a".rs, fontFamily = Missing())
    RemoteText("a", fontFamily = family)
    RemoteText("a".rs, color = missing.color, fontFamily = family)
    RemoteText(fontFamily = family)
    RemoteText("a".rs, fontFamily = "string")
    RemoteText("a".rs, wrong = 1, fontFamily = family)
    RemoteText("a".rs, fontFamily = family, fontFamily = null)
    RemoteText("a".rs, null, null, null, null, null, family, fontFamily = null)
    RemoteTextStyle(fontFamily = missing.font, color = missing.color)
    RemoteTextStyle(fontFamily = 1)
    RemoteTextStyle(null, null, null, null, 1)
    RemoteTextStyle(1, fontFamily = family)
    style.copy(fontFamily = missing.font)
    style.copy(fontFamily = 1)
    style.copy(wrong = 1, fontFamily = family)
    style.merge(missing.style, fontFamily = family)
    style.merge(null, null, fontFamily = family)
    missing.style.copy(fontFamily = family)
    missing.run { copy(fontFamily = family) }
    missing.run { style.copy(fontFamily = family) }
    missing.apply { RemoteText("a".rs, fontFamily = family) }
    missing.apply { RemoteTextStyle(fontFamily = family) }
    Missing { RemoteTextStyle(fontFamily = family) }
    Missing.Box { RemoteText("a".rs, fontFamily = family) }
    style.apply { missing.run { copy(fontFamily = family) } }
}

class Child : Missing() {
    fun use(style: RemoteTextStyle) {
        RemoteTextStyle(fontFamily = null)
        style.copy(fontFamily = null)
        style.run { copy(fontFamily = null) }
    }
}
