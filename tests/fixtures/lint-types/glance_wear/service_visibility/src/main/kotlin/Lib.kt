package slib
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService as Real
open class P { private abstract class GlanceWearWidgetService; protected abstract class Prot : Real(); private abstract class Priv : Real(); companion object { abstract class InComp : Real() } }
interface I { abstract class GlanceWearWidgetService; abstract class InI : Real() }
open class P2 : P(), I
private typealias Base = Real
abstract class ViaPrivate : Base()
typealias Gen<T> = Generic<T>
abstract class Generic<T> : Real()
abstract class WearWidget2 : GlanceWearWidget()
abstract class Prot
abstract class Priv
abstract class InComp
abstract class InI
interface Marked
annotation class Assoc(val a: kotlin.reflect.KClass<*>)
