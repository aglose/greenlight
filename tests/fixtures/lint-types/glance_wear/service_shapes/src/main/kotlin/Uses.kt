package s.uses

import androidx.glance.wear.AssociateWithGlanceWearWidget
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import s.base.*
import s.base.BaseService.Nested
import kotlin.jvm.JvmSynthetic as Syn

abstract class W : GlanceWearWidget()

class A : BaseService<Int>() { override val widget: GlanceWearWidget get() = TODO() }
class B : Nested() { override val widget: GlanceWearWidget get() = TODO() }
class C : BaseService.Open()
class D : Delegate(2) { override val widget: GlanceWearWidget get() = TODO() }
class E : Marker.InInterface(), Marker { override val widget: GlanceWearWidget get() = TODO() }
@Assoc(W::class) class F : Delegate() { override val widget: GlanceWearWidget get() = TODO() }
@AssociateWithGlanceWearWidget(value = W::class) class G : Delegate() { override val widget: GlanceWearWidget get() = TODO() }
@Suppress("x") @Assoc(W::class) @Deprecated("") class H : Delegate() { override val widget: GlanceWearWidget get() = TODO() }
@AssociateWithGlanceWearWidget class I : Delegate() { override val widget: GlanceWearWidget get() = TODO() }
class J(override val widget: GlanceWearWidget) : GlanceWearWidgetService()
class K @JvmOverloads constructor(val a: Int = 1) : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class L(val a: Int = 1) : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
internal class M : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
private class N : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
final class O : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class P<T> : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class Q : GlanceWearWidgetService(), Runnable by Runnable({}) { override val widget: GlanceWearWidget get() = TODO() }
class R : GlanceWearWidgetService { constructor(a: Int) : super(); constructor() : this(1); override val widget: GlanceWearWidget get() = TODO() }
abstract class S : GlanceWearWidgetService() { class Impl : S() { override val widget: GlanceWearWidget get() = TODO() } }
sealed class T1 : GlanceWearWidgetService() { data object Impl : T1() { override val widget: GlanceWearWidget get() = TODO() }; class Impl2 : T1() { override val widget: GlanceWearWidget get() = TODO() } }
interface HasClass { class V : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; companion object : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
annotation class AnnClass { class V : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
enum class EnumClass { X; class V : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; object Y : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
@JvmInline value class ValueClass(val a: Int) {
    class V : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
    val getter: Any get() { class InGetter : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; return 1 }
    fun f() { class InFun : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
    init { class InInit : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
    companion object : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
}
class Places(val a: Any = run { class InDefault : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }) {
    init { class InInit : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
    val p = run { class InInitializer : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }
    val g get() = run { class InGetter : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }
    @get:Syn val h get() = run { class InSynthetic : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }
    val l by lazy { class InLazy : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }
    fun d(a: Any = run { class InParam : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }; 1 }) { }
    companion object { @JvmStatic fun s() { class InStatic : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } } }
    val o = object : Runnable { override fun run() { class InObject : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } } }
}
