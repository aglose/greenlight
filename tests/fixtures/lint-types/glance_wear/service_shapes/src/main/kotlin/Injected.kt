@file:Suppress("unused")
package p.services

import android.content.Context
import androidx.glance.wear.*
import androidx.glance.wear.core.*
import generated.Hilt

abstract class Injected(private val lazyWidget: Lazy<GlanceWearWidget>) : GlanceWearWidgetService() { override val widget get() = lazyWidget.value }
class Injected1 : Injected(lazy { TODO() })
class Recursive : Recursive2()
open class Recursive2 : Injected(lazy { TODO() }) { class In : Recursive2() }
abstract class AbstractNoMod : Injected(lazy { TODO() })
@Hilt class Unresolved1 : Injected(lazy { TODO() })
@Hilt abstract class Unresolved2 : Injected(lazy { TODO() })
@AssociateWithGlanceWearWidget(Missing::class) class MissingArg : Injected(lazy { TODO() })
@AssociateWithGlanceWearWidget() class NoArg : Injected(lazy { TODO() })
interface I
class WithDelegation(i: I) : Injected(lazy { TODO() }), I by i
class ByAliasedNested : Holder.Inner()
object Holder { abstract class Inner : Injected(lazy { TODO() }) }
open class Generic<T : GlanceWearWidgetService>
class NotAService : Generic<GlanceWearWidgetService>()
class NotAService2(val s: GlanceWearWidgetService)
class Conflicting : Hilt(), I
abstract class HiltGenerated : Hilt()
class ViaGenerated : HiltGenerated() 
typealias Base = Injected
class ViaAlias : Base(lazy { TODO() })
fun interface F { fun f(): GlanceWearWidgetService }
val f = F { class InLambda : Injected(lazy { TODO() }); InLambda() }
@JvmSynthetic fun syn() { class InSyn : Injected(lazy { TODO() }) }
fun <reified T> x() { class InX : Injected(lazy { TODO() }) }
