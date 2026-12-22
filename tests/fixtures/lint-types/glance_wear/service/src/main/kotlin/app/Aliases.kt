package app.aliases

import androidx.glance.wear.AssociateWithGlanceWearWidget as Associate
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService as WidgetService
import app.MyWidget

class AliasedSuperclass : WidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@Associate(MyWidget::class)
class AliasedAnnotation : WidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@[Associate(MyWidget::class)]
class AliasedAnnotationInList : WidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}
