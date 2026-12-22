package d.aliasanns

import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import kotlin.jvm.JvmField as Field
import kotlin.jvm.JvmName as Name
import kotlin.jvm.JvmOverloads as Overloads
import kotlin.jvm.JvmStatic as Static
import kotlin.jvm.JvmSynthetic as Synthetic
import kotlin.jvm.JvmInline as Inline

typealias Synth = JvmSyntheticAlias
typealias JvmSyntheticAlias = kotlin.jvm.JvmSynthetic
typealias Over = kotlin.jvm.JvmOverloads
typealias Stat = kotlin.jvm.JvmStatic
typealias Depr = kotlin.Deprecated

class A @Overloads constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class B @Over constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class C { @Synthetic val x = Default.copy(fontFamily = null); @field:Synthetic val y = Default.copy(fontFamily = null); @get:Synthetic val z get() = Default.copy(fontFamily = null); @Synth val w = Default.copy(fontFamily = null) }
class D { companion object { @Static fun f() = Default.copy(fontFamily = null); @Stat fun g() = Default.copy(fontFamily = null); @Static @Name("q") fun h(x: UInt) = Default.copy(fontFamily = null); @Static val i get() = Default.copy(fontFamily = null) } }
@Inline value class E(val a: Any?) { init { Default.copy(fontFamily = null) }; fun f() = Default.copy(fontFamily = null); val g get() = Default.copy(fontFamily = null) }
class F @Depr("", level = DeprecationLevel.HIDDEN) constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class G { @Field val x = Default.copy(fontFamily = null) }
class H { @[JvmField Suppress("x")] val x = Default.copy(fontFamily = null) }
