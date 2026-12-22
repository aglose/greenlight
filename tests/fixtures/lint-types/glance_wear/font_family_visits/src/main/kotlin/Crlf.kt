package d.crlf

import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

fun f() {
	/* 😀 é */ Default.copy(fontFamily = null)
    val été = "😀😀"; Default.copy(
		fontFamily = null
    )
}
