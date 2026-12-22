package app.other

import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import app.MyWidget

// An annotation of the same name from another package is another annotation.
annotation class AssociateWithGlanceWearWidget(val value: kotlin.reflect.KClass<*>)

@AssociateWithGlanceWearWidget(MyWidget::class)
class OtherPackagesAnnotation : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}
