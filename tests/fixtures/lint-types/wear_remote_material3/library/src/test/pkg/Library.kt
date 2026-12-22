package test.pkg

import androidx.compose.material3.LocalContentColor as PhoneContentColor
import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.wear.compose.material3.LocalContentColor
import androidx.wear.compose.material3.LocalTextStyle
import androidx.wear.compose.material3.LocalContentColor as Colored
import androidx.wear.compose.material3.LocalContentColor as IMPORT_ALIAS_1_LOCALCONTENTCOLOR
import androidx.wear.compose.material3.LocalTextStyle as IMPORT_ALIAS_2_LOCALTEXTSTYLE

@Composable
@RemoteComposable
fun Remote() {
    CompositionLocalProvider(LocalContentColor provides Color.Red) {
        val color = LocalContentColor.current
        val style = LocalTextStyle.current
    }
    CompositionLocalProvider(LocalTextStyle provides TextStyle(background = Color.Red)) { }
    val locals = arrayOf(LocalTextStyle, LocalContentColor)
}

@Composable
fun NotRemote() {
    CompositionLocalProvider(LocalContentColor provides Color.Red) { }
    CompositionLocalProvider(LocalTextStyle provides TextStyle(background = Color.Red)) { }
}

@Composable
@RemoteComposable
fun Alias() {
    Colored.current
    PhoneContentColor.current
    IMPORT_ALIAS_1_LOCALCONTENTCOLOR.current
    IMPORT_ALIAS_2_LOCALTEXTSTYLE.current
}

@Composable
@RemoteComposable
fun Qualified() {
    androidx.wear.compose.material3.LocalContentColor.current
    androidx.wear.compose.material3.LocalTextStyle.current
    androidx.compose.material3.LocalContentColor.current
}
