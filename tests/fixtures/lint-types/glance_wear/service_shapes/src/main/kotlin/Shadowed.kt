package s.shadowed

import s.shadowed.other.*
import androidx.glance.wear.GlanceWearWidget

class GlanceWearWidgetService { val widget = 1 }
open class Local1 : java.lang.Object()

class A : androidx.glance.wear.GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class Holder {
    abstract class GlanceWearWidgetService { abstract val widget: GlanceWearWidget }
    class B : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
}
class C : FromOther() { override val widget: GlanceWearWidget get() = TODO() }
class E : FakeFromOther() { override val widget: GlanceWearWidget get() = TODO() }
fun f() {
    abstract class Mid : androidx.glance.wear.GlanceWearWidgetService()
    class InLocal : Mid() { override val widget: GlanceWearWidget get() = TODO() }
}
class Inherits : ParentHolder() { class F : Inner() { override val widget: GlanceWearWidget get() = TODO() } }
