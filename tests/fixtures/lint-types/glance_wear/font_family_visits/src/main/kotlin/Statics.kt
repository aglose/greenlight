package c.statics

import android.view.View
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import androidx.compose.runtime.Composable
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import kotlin.jvm.JvmStatic as Static

interface Factory { fun create(): RemoteTextStyle; val style: RemoteTextStyle }

class Statics<K> {
    companion object : Factory {
        @JvmStatic override fun create() = Default.copy(fontFamily = null)
        @JvmStatic override val style: RemoteTextStyle get() = Default.copy(fontFamily = null)
        @Static fun alias() = Default.copy(fontFamily = null)
        @JvmStatic fun color(color: Color) = Default.copy(fontFamily = null)
        @JvmStatic fun dp(dp: Dp?) = Default.copy(fontFamily = null)
        @JvmStatic fun dps(dp: List<Dp>) = Default.copy(fontFamily = null)
        @JvmStatic fun dpArray(dp: Array<Dp>) = Default.copy(fontFamily = null)
        @JvmStatic fun ulong(vararg dp: ULong) = Default.copy(fontFamily = null)
        @JvmStatic fun ulongs(dp: ULongArray) = Default.copy(fontFamily = null)
        @JvmStatic fun receiver(block: Dp.() -> Unit) = Default.copy(fontFamily = null)
        @JvmStatic fun composable(block: @Composable (Dp) -> Unit) = Default.copy(fontFamily = null)
        @JvmStatic @Composable fun composed(content: @Composable () -> Unit) = Default.copy(fontFamily = null)
        @JvmStatic fun unit(): TextUnit { Default.copy(fontFamily = null); return TextUnit.Unspecified }
        @JvmStatic fun offset(offset: Offset = Offset.Zero) { Default.copy(fontFamily = null) }
        @JvmStatic operator fun invoke() = Default.copy(fontFamily = null)
        @JvmStatic protected fun protected() = Default.copy(fontFamily = null)
        @JvmStatic tailrec fun tail(n: Int): Any = if (n == 0) Default.copy(fontFamily = null) else tail(n - 1)
        @JvmStatic infix fun String.infix(other: String) = Default.copy(fontFamily = null)
        @JvmStatic fun <T : Comparable<T>> bounded(value: T) where T : CharSequence = Default.copy(fontFamily = null)
        @JvmStatic fun <T : Dp?> boundedValue(value: T) = Default.copy(fontFamily = null)
        @JvmStatic fun <T> outer(value: Statics<T>) = Default.copy(fontFamily = null)
        @JvmStatic fun missing(value: Missing) = Default.copy(fontFamily = null)
        @JvmStatic fun classes() {
            class Local(val style: RemoteTextStyle = Default.copy(fontFamily = null), size: Int = 1) {
                init { Default.copy(fontFamily = null) }
                val x = Default.copy(fontFamily = null)
            }
            val lambda = { Default.copy(fontFamily = null) }
        }
        @JvmStatic fun setter(view: View) { view.tag = Default.copy(fontFamily = null) }
        @JvmStatic val initialized: RemoteTextStyle = Default.copy(fontFamily = null)
        @JvmStatic val lazy by lazy { Default.copy(fontFamily = null) }
        @JvmStatic var both: Int = 1
            get() { Default.copy(fontFamily = null); return field }
            set(value) { Default.copy(fontFamily = null); field = value }
        @JvmStatic var typedSetter: Dp = Dp(1f)
            get() { Default.copy(fontFamily = null); return field }
            set(value) { Default.copy(fontFamily = null); field = value }
        @JvmStatic lateinit var late: RemoteTextStyle
        @JvmStatic val String.ext get() = Default.copy(fontFamily = null)
        @JvmStatic val Dp.ext get() = Default.copy(fontFamily = null)
        @JvmStatic val inferredDp get() = Dp(Default.copy(fontFamily = null).hashCode().toFloat())
        @JvmStatic fun inferredDpFun() = Dp(Default.copy(fontFamily = null).hashCode().toFloat())
        @JvmStatic @JvmName("named") fun named() = Default.copy(fontFamily = null)
        @JvmStatic @Throws(Exception::class) fun throws() = Default.copy(fontFamily = null)
        @JvmStatic @Synchronized fun synchronized() = Default.copy(fontFamily = null)
        @JvmStatic @PublishedApi internal fun published() = Default.copy(fontFamily = null)
        @JvmStatic internal val internalGetter get() = Default.copy(fontFamily = null)
        @JvmStatic private var privateSet = 1
            set(value) { Default.copy(fontFamily = null); field = value }
        @JvmStatic @Deprecated("", ReplaceWith("x"), DeprecationLevel.ERROR) fun error() = Default.copy(fontFamily = null)
        @JvmStatic @Deprecated("", ReplaceWith("x")) fun warning() = Default.copy(fontFamily = null)
        @JvmStatic inline fun <T> inlined(crossinline block: () -> T) = Default.copy(fontFamily = null)
        @JvmStatic fun nothing(n: Nothing?): Nothing = throw IllegalStateException(Default.copy(fontFamily = null).toString())
        @JvmStatic fun clash() = Default.copy(fontFamily = null)
    }

    fun clash(value: Int) = Default.copy(fontFamily = null)
}

object Obj {
    @JvmStatic fun f() = Default.copy(fontFamily = null)
    @JvmStatic val g get() = Default.copy(fontFamily = null)
    class In { companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) } }
}

interface WithCompanion {
    companion object {
        @JvmStatic fun f() = Default.copy(fontFamily = null)
        @JvmStatic val g get() = Default.copy(fontFamily = null)
        @JvmField val h = Default.copy(fontFamily = null)
        val i = Default.copy(fontFamily = null)
        @JvmStatic private fun p() = Default.copy(fontFamily = null)
    }
}

sealed interface SealedWith {
    companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) }
}

fun interface FunWith {
    fun run()
    companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) }
}

sealed class SealedClass { companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) } }

abstract class AbstractClass { companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) } }

data class DataClass(val a: Int = 1) { companion object { @JvmStatic fun f() = Default.copy(fontFamily = null) } }

class InnerHolder { inner class In { val x = Default.copy(fontFamily = null) } }

fun local() {
    class LocalWith {
        val x = Default.copy(fontFamily = null)
    }
}
