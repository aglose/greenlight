package suse
import androidx.glance.wear.*
import androidx.glance.wear.AssociateWithGlanceWearWidget as Real
import slib.*
import slib.Assoc as AssociateWithGlanceWearWidget
class A1 : P() { class S : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; class T : Prot() { override val widget: GlanceWearWidget get() = TODO() }; class U : Priv(); class V : InComp() }
class A2 : P2() { class S : GlanceWearWidgetService(); class T : InI() }
class A3 : I { class S : GlanceWearWidgetService(); class T : InI() }
class A4 : ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() }
class A5 : Gen<Int>() { override val widget: GlanceWearWidget get() = TODO() }
@AssociateWithGlanceWearWidget(String::class) class A6 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@Real(GlanceWearWidget::class) class A7 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@field:Real(GlanceWearWidget::class) class A8 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@[Real(GlanceWearWidget::class)] class A9 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@[Suppress("a") Real(GlanceWearWidget::class)] class A10 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@Suppress("a")
@androidx.glance.wear.AssociateWithGlanceWearWidget(
    GlanceWearWidget::class
)
// c
internal class A11 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class A12<GlanceWearWidgetService> { inner class S : slib.Generic<Int>() { override val widget: GlanceWearWidget get() = TODO() } }
class A13 : androidx.glance.wear.GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO(); abstract class In : slib.ViaPrivate(); inner class X : In() { override val widget: GlanceWearWidget get() = TODO() } }
fun g() { abstract class GlanceWearWidgetService; class S : GlanceWearWidgetService(); object : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO(); inner class In : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } }
enum class A14 { X { val s = object : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } ; fun f() { class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } }; }
class A15 : slib.ViaPrivate { constructor() { class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } ; constructor(a: Int) : super() { class S2 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } ; override val widget: GlanceWearWidget get() = TODO() }
expect class A16 : GlanceWearWidgetService
actual class A17 : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
external class A18 : GlanceWearWidgetService
interface A19 { fun f() { class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } }; private class T : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } }
val a20 = run { val x = object : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() }; class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() }; x }
val a21: Any by lazy { class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() }; 1 }
fun a22(b: Boolean) { if (b) { class S : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } else { class S2 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } }; try { class S3 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } catch (e: Exception) { class S4 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } }; when { b -> { class S5 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() }; Unit }; else -> { class S6 : slib.ViaPrivate() { override val widget: GlanceWearWidget get() = TODO() } } } }
