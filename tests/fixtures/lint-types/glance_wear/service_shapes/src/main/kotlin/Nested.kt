package q.services

import androidx.glance.wear.*

sealed class Wear : GlanceWearWidgetService() {
    class Small : Wear() { override val widget: GlanceWearWidget get() = TODO() }
    data object Big : Wear() { override val widget: GlanceWearWidget get() = TODO() }
}
abstract class Base : GlanceWearWidgetService() {
    class Impl : Base() { override val widget: GlanceWearWidget get() = TODO() }
}
class Holder {
    abstract class GlanceWearWidgetService
    class Not : GlanceWearWidgetService()
}
open class Parent { abstract class GlanceWearWidgetService }
class Child : Parent() { class Not2 : GlanceWearWidgetService(); inner class Not3 : GlanceWearWidgetService() }
class Rec : Rec()
@AssociateWithGlanceWearWidget(GlanceWearWidget::class) @Suppress("GlanceWearWidgetAnnotationMissing") class Both : Base() { override val widget: GlanceWearWidget get() = TODO() }
@SuppressWarnings("GlanceWearWidgetAnnotationMissing") class Sw : Base() { override val widget: GlanceWearWidget get() = TODO() }
class Ann { annotation class AssociateWithGlanceWearWidget; @AssociateWithGlanceWearWidget class In : Base() { override val widget: GlanceWearWidget get() = TODO() } }
