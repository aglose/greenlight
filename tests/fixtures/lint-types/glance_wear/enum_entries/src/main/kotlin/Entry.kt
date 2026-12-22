package entry
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import androidx.glance.wear.GlanceWearWidgetService

@JvmInline value class W(val a: Int)
fun w() = W(1)
abstract class Shape(a: Any?)
enum class E(val e: Any? = null) {
    A {
        fun plain() = Default.copy(fontFamily = null)
        private fun priv() = Default.copy(fontFamily = null)
        internal fun intern() = Default.copy(fontFamily = null)
        protected fun prot() = Default.copy(fontFamily = null)
        suspend fun susp() = Default.copy(fontFamily = null)
        private suspend fun privSusp() = Default.copy(fontFamily = null)
        fun ret(): W { Default.copy(fontFamily = null); return w() }
        fun retInferred() = w().also { Default.copy(fontFamily = null) }
        fun param(w: W) = Default.copy(fontFamily = null)
        fun paramDefault(w: Any? = Default.copy(fontFamily = null)) = 1
        fun paramNullable(w: W?) = Default.copy(fontFamily = null)
        fun paramList(w: List<W>) = Default.copy(fontFamily = null)
        fun paramFun(w: (W) -> Unit) = Default.copy(fontFamily = null)
        fun uint(w: UInt) = Default.copy(fontFamily = null)
        fun retUint(): UInt { Default.copy(fontFamily = null); return 1u }
        fun result(w: Result<Int>) = Default.copy(fontFamily = null)
        fun retResult(): Result<Int> { Default.copy(fontFamily = null); return Result.success(1) }
        fun W.recv() = Default.copy(fontFamily = null)
        @JvmName("named") fun named(w: W) = Default.copy(fontFamily = null)
        @JvmSynthetic fun synth() = Default.copy(fontFamily = null)
        @Deprecated("", level = DeprecationLevel.HIDDEN) fun hidden() = Default.copy(fontFamily = null)
        @Deprecated("") fun deprecated() = Default.copy(fontFamily = null)
        inline fun <reified T> reif() = Default.copy(fontFamily = null)
        inline fun <T> inl(f: () -> T) = Default.copy(fontFamily = null)
        fun <T> gen(t: T) = Default.copy(fontFamily = null)
        fun <T : W> genBound(t: T) = Default.copy(fontFamily = null)
        fun unresolved(t: Missing) = Default.copy(fontFamily = null)
        @JvmOverloads fun over(a: Int = 1, b: Any? = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)
        override fun toString() = Default.copy(fontFamily = null).toString()
        override fun over() = Default.copy(fontFamily = null)
        override fun overW(w: W) = Default.copy(fontFamily = null)
        val prop = Default.copy(fontFamily = null)
        private val privProp = Default.copy(fontFamily = null)
        val propW: W = w().also { Default.copy(fontFamily = null) }
        val propWInf = w().also { Default.copy(fontFamily = null) }
        val propGet get() = Default.copy(fontFamily = null)
        private val privGet get() = Default.copy(fontFamily = null)
        val propGetW: W get() { Default.copy(fontFamily = null); return w() }
        val propGetWInf get() = w().also { Default.copy(fontFamily = null) }
        private val privGetW: W get() { Default.copy(fontFamily = null); return w() }
        var propSet: Any? = null
            set(v) { Default.copy(fontFamily = null) }
        var propSetW: W = w()
            set(v) { Default.copy(fontFamily = null) }
        private var privSet: Any? = null
            set(v) { Default.copy(fontFamily = null) }
        val W.extProp get() = Default.copy(fontFamily = null)
        val lazyW: W by lazy { Default.copy(fontFamily = null); w() }
        val lazyP by lazy { Default.copy(fontFamily = null); 1 }
        @get:JvmName("x") val named2: W get() { Default.copy(fontFamily = null); return w() }
        @get:JvmSynthetic val synth2: Any? get() { Default.copy(fontFamily = null); return w() }
        lateinit var late: Any
        init { Default.copy(fontFamily = null) }
        fun local() { class L { fun f() = Default.copy(fontFamily = null); fun g(): W { Default.copy(fontFamily = null); return w() } }; class S : GlanceWearWidgetService(); object : GlanceWearWidgetService() { fun h() = Default.copy(fontFamily = null) } }
        fun localW(): W { class S : GlanceWearWidgetService(); return w() }
        val holder = object { fun f(): W { Default.copy(fontFamily = null); return w() }; private fun g() = Default.copy(fontFamily = null); inner class S : GlanceWearWidgetService() }
        inner class In { fun f() = Default.copy(fontFamily = null) }
    };
    fun ret(): W { Default.copy(fontFamily = null); return w() }
    private fun priv(w: W) = Default.copy(fontFamily = null)
    open fun over(): Any? = 1
    open fun overW(w: W): Any? = 1
    val propGetW: W get() { Default.copy(fontFamily = null); return w() }
    @JvmSynthetic fun synth() = Default.copy(fontFamily = null)
}
