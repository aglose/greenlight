package app.unresolved

import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import app.MyWidget
import missing.Unknown

// The annotation's class is not on the classpath.
@missing.AssociateWithGlanceWearWidget(MyWidget::class)
class UnresolvedAnnotation : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@Unknown
class UnresolvedOther : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

class UnresolvedInterface : GlanceWearWidgetService(), Unknown {
    override val widget: GlanceWearWidget = MyWidget()
}

class UnresolvedSuperclass : Unknown() {
    val widget: GlanceWearWidget = MyWidget()
}
