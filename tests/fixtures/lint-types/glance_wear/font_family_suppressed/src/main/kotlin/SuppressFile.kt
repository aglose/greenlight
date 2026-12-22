@file:Suppress("WearWidgetCustomFontFamily", "GlanceWearWidgetAnnotationMissing")

package a.suppressfile

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService

val x = RemoteTextStyle(fontFamily = null)

class S : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}
