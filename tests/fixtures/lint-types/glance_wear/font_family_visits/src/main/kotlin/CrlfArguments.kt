package p.crlf

import androidx.compose.remote.creation.compose.text.RemoteTextStyle

/* 😀 */ val a = RemoteTextStyle(/* é😀 */ fontFamily /*x*/ = null)
val b = "😀" to RemoteTextStyle(
	fontFamily
 =
 null,
)
val c = RemoteTextStyle(null,null,null,null,
  /* c */ null
)
// RemoteTextStyle(fontFamily = null)
val d = "RemoteTextStyle(fontFamily = null)"
