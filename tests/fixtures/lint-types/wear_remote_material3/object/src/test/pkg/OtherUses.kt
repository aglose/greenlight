package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import test.other.Else as LocalContentColor
import test.other.LocalContentColor as IMPORT_ALIAS_3_LOCALCONTENTCOLOR
import test.other.LocalTextStyle

@Composable
@RemoteComposable
fun Others() {
    LocalContentColor.current
    IMPORT_ALIAS_3_LOCALCONTENTCOLOR.current
    LocalTextStyle.current
}
