package s.shadowed.other

import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService

abstract class FromOther : GlanceWearWidgetService()
abstract class FakeFromOther { abstract val widget: GlanceWearWidget }
open class ParentHolder { abstract class Inner : GlanceWearWidgetService() }
