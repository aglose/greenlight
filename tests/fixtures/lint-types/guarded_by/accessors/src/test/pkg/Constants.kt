package c

import androidx.annotation.GuardedBy

interface I { companion object {
    private const val a = "1"
    const val b = "1"
    internal const val c = "1"
    @JvmField val d = "1"
    private val e = "1"
    val f = "1"
    @GuardedBy("a") fun fa() = 1
    @GuardedBy("b") fun fb() = 1
    @GuardedBy("c") fun fc() = 1
    @GuardedBy("d") fun fd() = 1
    @GuardedBy("e") fun fe() = 1
    @GuardedBy("f") fun ff() = 1
    @GuardedBy("I.a") fun ga() = 1
    @GuardedBy("I.b") fun gb() = 1
    @GuardedBy("I.d") fun gd() = 1
    @GuardedBy("Companion.a") fun ha() = 1
    @GuardedBy("Companion.b") fun hb() = 1
    @GuardedBy("a") private var pa = 1
    @GuardedBy("b") private var pb = 1
    @GuardedBy("d") private var pd = 1
    @GuardedBy("e") private var pe = 1
    @GuardedBy("I.a") private var qa = 1
    @GuardedBy("I.b") private var qb = 1
    fun u() { fa(); fb(); fc(); fd(); fe(); ff(); ga(); gb(); gd(); ha(); hb(); pa; pb; pd; pe; qa; qb; synchronized(a) { fa(); ga(); ha(); pa; qa }; synchronized(b) { fb(); gb(); hb(); pb; qb }; synchronized(d) { fd(); gd(); pd }; synchronized(e) { fe(); pe } }
  }
  @GuardedBy("a") fun ia() = 1
  @GuardedBy("b") fun ib() = 1
  fun v() { fa(); fb(); fd(); ga(); gb(); ia(); ib(); synchronized(a) { fa(); ga(); ia(); pa; qa }; synchronized(b) { fb(); gb(); ib() } }
}
class K { companion object {
    private const val a = "1"
    const val b = "1"
    internal const val c = "1"
    @JvmField val d = "1"
    private val e = "1"
    val f = "1"
    @GuardedBy("a") fun fa() = 1
    @GuardedBy("b") fun fb() = 1
    @GuardedBy("c") fun fc() = 1
    @GuardedBy("d") fun fd() = 1
    @GuardedBy("e") fun fe() = 1
    @GuardedBy("f") fun ff() = 1
    @GuardedBy("K.a") fun ga() = 1
    @GuardedBy("K.b") fun gb() = 1
    @GuardedBy("Companion.a") fun ha() = 1
    @GuardedBy("Companion.b") fun hb() = 1
    @GuardedBy("a") private var pa = 1
    @GuardedBy("b") private var pb = 1
    @GuardedBy("K.a") private var qa = 1
    fun u() { fa(); fb(); fc(); fd(); fe(); ff(); ga(); gb(); ha(); hb(); pa; pb; qa; synchronized(a) { fa(); ga(); ha(); pa; qa }; synchronized(b) { fb(); gb(); hb(); pb } }
  }
  @GuardedBy("a") fun ia() = 1
  @GuardedBy("b") fun ib() = 1
  fun v() { fa(); fb(); fd(); ga(); gb(); ia(); ib(); synchronized(a) { fa(); ga(); ia(); pa; qa }; synchronized(b) { fb(); gb(); ib() } }
}
class R { @GuardedBy("this") private fun a(i: Int) = 1; @GuardedBy("this") fun b(i: Any): String = ""; fun u(o: R) { o::a; o::b; this::a; R::a; R::b; ::a; ::b; a(1); o.b(1) } }
fun r(o: R) { o::b; R::b; o.b(1) }
