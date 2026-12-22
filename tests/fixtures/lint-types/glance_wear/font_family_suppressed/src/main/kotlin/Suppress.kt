package a.suppress

import android.annotation.SuppressLint
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText

@Composable
fun Args(family: RemoteFontFamily?, style: RemoteTextStyle) {
    RemoteText("a".rs, fontFamily = @Suppress("WearWidgetCustomFontFamily") family)
    RemoteText("b".rs, fontFamily = @SuppressLint("WearWidgetCustomFontFamily") (family))
    RemoteText("c".rs, fontFamily = (@Suppress("WearWidgetCustomFontFamily") family))
    RemoteText("d".rs, fontFamily = (@Suppress("WearWidgetCustomFontFamily") family)!!)
    style.copy(fontFamily = @Suppress("WearWidgetCustomFontFamily") family)
    @Suppress("WearWidgetCustomFontFamily") style.copy(fontFamily = family)
    @Suppress("WearWidgetCustomFontFamily")
    style.copy(fontFamily = family)
    //noinspection WearWidgetCustomFontFamily
    style.copy(fontFamily = family)
    // noinspection WearWidgetCustomFontFamily
    style.copy(
        color = null,
        fontFamily = family,
    )
    style.copy(
        color = null,
        //noinspection WearWidgetCustomFontFamily
        fontFamily = family,
    )
    style.copy(
        color = null,
        // noinspection WearWidgetCustomFontFamily
        fontFamily = family,
    )
    RemoteText(
        "x".rs, //noinspection WearWidgetCustomFontFamily
        fontFamily = family,
    )
    RemoteText(
        "x".rs,
        /* noinspection WearWidgetCustomFontFamily */ fontFamily = family,
    )
    RemoteText(
        "x".rs,
        fontFamily = //noinspection WearWidgetCustomFontFamily
            family,
    )
    RemoteText(
        "x".rs,
        fontFamily =
            //noinspection WearWidgetCustomFontFamily
            @Suppress("unused") family,
    )
    @Suppress("WearWidgetCustomFontFamily")
    val local = style.copy(fontFamily = family)
    @SuppressLint("WearWidgetCustomFontFamily") val local2 = style.copy(fontFamily = family)
    RemoteText(
        text = @Suppress("WearWidgetCustomFontFamily") "x".rs,
        fontFamily = family,
    )
    val a = @Suppress("WearWidgetCustomFontFamily") listOf(style.copy(fontFamily = family))
    val b = listOf(@Suppress("WearWidgetCustomFontFamily") style.copy(fontFamily = family), style.copy(fontFamily = family))
    val c = @Suppress("WearWidgetCustomFontFamily") style.copy(fontFamily = null).copy(fontFamily = family)
    val d = @Suppress("WearWidgetCustomFontFamily") { style.copy(fontFamily = null) }
}

@SuppressLint("WearWidgetCustomFontFamily")
fun onFun(style: RemoteTextStyle) = style.copy(fontFamily = null)

@Suppress("unused", "WearWidgetCustomFontFamily")
class OnClass(val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null)) {
    val x = style.copy(fontFamily = null)
}

class OnParam(@Suppress("WearWidgetCustomFontFamily") val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null))

class OnParam2(@param:Suppress("WearWidgetCustomFontFamily") val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null))

class OnParam3(@SuppressLint("WearWidgetCustomFontFamily") val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null))

class OnProperty {
    @Suppress("WearWidgetCustomFontFamily")
    val x = RemoteTextStyle(fontFamily = null)

    @get:Suppress("WearWidgetCustomFontFamily")
    val y get() = RemoteTextStyle(fontFamily = null)

    val z
        @Suppress("WearWidgetCustomFontFamily")
        get() = RemoteTextStyle(fontFamily = null)

    //noinspection WearWidgetCustomFontFamily
    val w = RemoteTextStyle(fontFamily = null)

    /** noinspection WearWidgetCustomFontFamily */
    val v = RemoteTextStyle(fontFamily = null)

    @Suppress("all")
    val u = RemoteTextStyle(fontFamily = null)

    @Suppress("Correctness")
    val t = RemoteTextStyle(fontFamily = null)

    @Suppress("AndroidLintWearWidgetCustomFontFamily")
    val s = RemoteTextStyle(fontFamily = null)
}
