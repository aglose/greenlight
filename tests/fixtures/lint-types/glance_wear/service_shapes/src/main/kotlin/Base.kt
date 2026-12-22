package s.base

import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import androidx.glance.wear.AssociateWithGlanceWearWidget

typealias WidgetServiceAlias = GlanceWearWidgetService
typealias Assoc = AssociateWithGlanceWearWidget

abstract class BaseService<T : Any> : GlanceWearWidgetService() {
    abstract class Nested : BaseService<String>()
    open class Open : Nested() { override val widget: GlanceWearWidget get() = TODO() }
}

abstract class Delegate(val x: Int = 1) : WidgetServiceAlias()

interface Marker { abstract class InInterface : GlanceWearWidgetService() }
