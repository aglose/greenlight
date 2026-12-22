package d.exprs

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

open class Holder(open val family: RemoteFontFamily?) { operator fun get(i: Int): RemoteFontFamily? = null }
class Sub(override val family: RemoteFontFamily?) : Holder(family) {
    fun a() = Default.copy(fontFamily = super.family)
    fun b() = Default.copy(fontFamily = super<Holder>.family)
    fun c() = Default.copy(fontFamily = this@Sub.family)
    fun d() = Default.copy(fontFamily = this[0])
}
fun ops(f: RemoteFontFamily?, h: Holder, l: List<RemoteFontFamily?>, flag: Boolean) {
    Default.copy(fontFamily = h[0])
    Default.copy(fontFamily = l[0])
    Default.copy(fontFamily = l.firstOrNull { it != null })
    Default.copy(fontFamily = f.let { it ?: return })
    Default.copy(fontFamily = f?.let { it } ?: h.family)
    Default.copy(fontFamily = (f?.let { it }) ?: h.family)
    Default.copy(fontFamily = ((f ?: h.family)))
    Default.copy(fontFamily = f ?: h.family ?: null)
    Default.copy(fontFamily = (f ?: h.family) as RemoteFontFamily?)
    Default.copy(fontFamily = (f ?: h.family)!!)
    Default.copy(fontFamily = if (flag) f ?: h.family else null)
    Default.copy(fontFamily = if (flag) { f } else { null })
    Default.copy(fontFamily = when { flag -> f; else -> null })
    Default.copy(fontFamily = when (flag) { true -> f ?: h.family; false -> null })
    Default.copy(fontFamily = try { f } finally { })
    Default.copy(fontFamily = run<RemoteFontFamily?> { null })
    Default.copy(fontFamily = h::family.get())
    Default.copy(fontFamily = Holder::family.get(h))
    Default.copy(fontFamily = h.family as? RemoteFontFamily)
    Default.copy(fontFamily = f.takeIf { flag })
    Default.copy(fontFamily = null as RemoteFontFamily?)
    Default.copy(fontFamily = (null))
    Default.copy(fontFamily = /* comment */ f)
    Default.copy(/* before */ fontFamily = f)
    Default.copy(/* before */ fontFamily /* mid */ = /* after */ f /* end */)
    Default.copy(null, null, null, null, /* before */ f)
    Default.copy(null, null, null, null, f, letterSpacing = null)
    Default.copy(color = null, null, null, null, f)
    Default.copy(fontFamily = f, color = null, )
    Default.copy(null, null, null, null, (f))
    Default.copy(null, null, null, null, (f ?: null))
    Default.copy(null, null, null, null, f?.let { it } ?: null)
    Default.copy(null, null, null, null, @Suppress("x") (f))
    Default.copy(null, null, null, null, l@ f)
    Default . copy ( fontFamily = f )
    Default
        .copy(fontFamily = f)
        // a comment
        .copy(
            fontFamily = f
        )
    Default?.copy(fontFamily = f)
    Default!!.copy(fontFamily = f)
    (Default).copy(fontFamily = f)
    `Default`.`copy`(`fontFamily` = f)
    val x = Default.copy(fontFamily = Default.copy(fontFamily = f).fontFamily)
    Default.copy(fontFamily = f).let(::println)
    Default.copy(fontFamily = f) to Default.merge(fontFamily = f)
    Default.copy(fontFamily = f) == Default || Default != Default.copy(fontFamily = f)
    val (a, b) = Default.copy(fontFamily = f) to 1
    throw IllegalStateException("${Default.copy(fontFamily = f)} $f ${"${Default.copy(fontFamily = f)}"}")
}
fun unary(f: RemoteFontFamily?) {
    var i = 0
    i += Default.copy(fontFamily = f).hashCode()
    i = -Default.copy(fontFamily = f).hashCode()
    while (Default.copy(fontFamily = f) == null) { Default.copy(fontFamily = f); break }
    do { val y = Default.copy(fontFamily = f) } while (Default.copy(fontFamily = f) == null)
    for (z in 0..Default.copy(fontFamily = f).hashCode()) { }
    if (Default.copy(fontFamily = f) is Any && Default.copy(fontFamily = f) in listOf(Default.copy(fontFamily = f))) { }
    when (val w = Default.copy(fontFamily = f)) { is Any -> { }; in listOf(Default.copy(fontFamily = f)) -> { }; else -> Default.copy(fontFamily = f) }
    when { Default.copy(fontFamily = f) == null, Default.copy(fontFamily = f) == null -> { } }
    try { Default.copy(fontFamily = f) } catch (e: Exception) { Default.copy(fontFamily = f) } finally { Default.copy(fontFamily = f) }
    label@ for (q in 1..2) { Default.copy(fontFamily = f); continue@label }
    Default.copy(fontFamily = f) ?: Default.copy(fontFamily = f)
    null ?: Default.copy(fontFamily = f) ?: Default.copy(fontFamily = f)
    f ?: run { Default.copy(fontFamily = f) }
    val e = f ?: Default.copy(fontFamily = f)
    val o = f?.let { Default.copy(fontFamily = f) } ?: return
    return Default.copy(fontFamily = f).let { }
}
fun dead(f: RemoteFontFamily?) { return; Default.copy(fontFamily = f) }
fun elvisNested(f: RemoteFontFamily?) = Default.copy(fontFamily = f ?: Default.copy(fontFamily = f).fontFamily)
