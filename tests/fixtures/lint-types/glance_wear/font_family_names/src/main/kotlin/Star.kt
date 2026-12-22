package a.star

import a.star.other.*
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.*
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.*

@Composable
fun Star(family: RemoteFontFamily?) {
    RemoteText("own package".rs, fontFamily = family)
    RemoteTextStyle(fontFamily = family)
    RemoteTextStyle(fontFamily = family).copy(fontFamily = family)
}
