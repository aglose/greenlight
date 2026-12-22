package test.crlf

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder as PB

typealias TB = PrimaryLayout.Builder

class Wrap(val b: PrimaryLayout.Builder) {
	fun setResponsiveContentInsetEnabled(x: Boolean) = this
	fun build() = b.build()
}

fun setResponsiveContentInsetEnabled(x: Boolean) = 1

fun <T> id(t: T): T = t

fun names(d: DeviceParameters, on: Boolean) {
	PB(d).build()
	TB(d).setResponsiveContentInsetEnabled(true)
	TB(d).setResponsiveContentInsetEnabled(enabled = true)
	(TB(d)).setResponsiveContentInsetEnabled(true)
	(TB(d) as PB).setResponsiveContentInsetEnabled(true)
	(TB(d) as? PB)?.setResponsiveContentInsetEnabled(true)
	TB(deviceParameters = d).setResponsiveContentInsetEnabled(true)
	TB(d)?.setResponsiveContentInsetEnabled(true)
	TB(d)!!.setResponsiveContentInsetEnabled(true)
	id(TB(d)).setResponsiveContentInsetEnabled(true)
	id(TB(d).setResponsiveContentInsetEnabled(true))
	@Suppress("a") TB(d).setResponsiveContentInsetEnabled(true)
	l@ TB(d).setResponsiveContentInsetEnabled(true)
	Wrap(TB(d)).setResponsiveContentInsetEnabled(true)
	TB(d).run { setResponsiveContentInsetEnabled(true) }
	TB(d).also { setResponsiveContentInsetEnabled(true) }
	TB(d).apply { Wrap(this).setResponsiveContentInsetEnabled(true) }
	TB(d).setContent(c()).setResponsiveContentInsetEnabled(true).build().toString().length
	TB(d).setResponsiveContentInsetEnabled(true).setResponsiveContentInsetEnabled(true)
	TB(d).setResponsiveContentInsetEnabled(@Suppress("x") true)
	TB(d).setResponsiveContentInsetEnabled({ true }())
	TB(d).setResponsiveContentInsetEnabled(!(!true))
	TB(d).setResponsiveContentInsetEnabled(if (on) { true } else { true })
	TB(d).setResponsiveContentInsetEnabled(if (true) { true } else { false })
	TB(d).setResponsiveContentInsetEnabled(1 == 1 && 2 >= 2)
	TB(d).setResponsiveContentInsetEnabled("a" < "b")
	TB(d).setResponsiveContentInsetEnabled(on || true)
}

fun c(): LayoutElement = TODO()

fun flows(d: DeviceParameters, on: Boolean, n: Int?) {
	val a = TB(d)
	if (on) { a.setResponsiveContentInsetEnabled(true) } else { a.setContent(c()) }
	val b = TB(d)
	val b2 = b.setContent(c())
	val b3 = b2.apply { setContent(c()) }
	b3.setResponsiveContentInsetEnabled(true)
	var e: PB? = null
	e = TB(d)
	e?.setResponsiveContentInsetEnabled(true)
	var f = TB(d)
	f = f.setResponsiveContentInsetEnabled(true).setContent(c())
	val g = TB(d)
	listOf(1).forEach { g.setResponsiveContentInsetEnabled(true) }
	val h = TB(d)
	n?.let { h.setResponsiveContentInsetEnabled(it > 1) }
	val i = TB(d)
	val i2 = object : Runnable { override fun run() { i.setResponsiveContentInsetEnabled(true) } }
	val j = TB(d)
	val j2 = { j.setResponsiveContentInsetEnabled(true) }
	val k = arrayOfNulls<PB>(1)
	k[0] = TB(d)
	k[0]!!.setResponsiveContentInsetEnabled(true)
	val m = mutableListOf<PB>()
	m += TB(d)
	m.first().setResponsiveContentInsetEnabled(true)
	val p = when { on -> TB(d); else -> TB(d) }.setResponsiveContentInsetEnabled(true)
	val q = (if (on) TB(d) else TB(d).setContent(c())).setResponsiveContentInsetEnabled(true)
	val r = when { on -> TB(d).setResponsiveContentInsetEnabled(true); else -> null } ?: TB(d)
	val s = TB(d).takeUnless { on } ?: TB(d).setResponsiveContentInsetEnabled(true)
	val t = TB(d)
	t.run { this }.setResponsiveContentInsetEnabled(true)
	val u = TB(d)
	u.let { it }.setResponsiveContentInsetEnabled(true)
	val v = TB(d)
	v.let { x -> x }.let { y -> y.setResponsiveContentInsetEnabled(true) }
	val w = TB(d)
	with(w) { also { it.setResponsiveContentInsetEnabled(true) } }
	val x = TB(d)
	val y = x
	val z = y
	x.setContent(c())
	z.setResponsiveContentInsetEnabled(true)
}

fun shadow(d: DeviceParameters) {
	val a = TB(d)
	run {
	    val a = Wrap(TB(d))
	    a.setResponsiveContentInsetEnabled(true)
	}
	val b = TB(d)
	listOf(EdgeContentLayout.Builder(d)).forEach { b -> b.setResponsiveContentInsetEnabled(true) }
	val it = TB(d)
	EdgeContentLayout.Builder(d).let { it.setResponsiveContentInsetEnabled(true) }
	val e = TB(d).also { a -> a.setContent(c()) }
	e.apply { b.apply { this.setResponsiveContentInsetEnabled(true) } }
}

fun ret(d: DeviceParameters, on: Boolean): PB = when {
	on -> TB(d)
	else -> TB(d).setResponsiveContentInsetEnabled(true)
}

fun useRet(d: DeviceParameters) = ret(d, true).setResponsiveContentInsetEnabled(true)

fun ret2(d: DeviceParameters): PB {
	val b = TB(d)
	b.setContent(c())
	return b
}

fun PB.done() = build()
fun PB.on() = apply { setResponsiveContentInsetEnabled(true) }
fun passed(b: PB, on: Boolean) = b.setResponsiveContentInsetEnabled(on)

fun viaFn(d: DeviceParameters) {
	val b = TB(d)
	b.on()
	val e = TB(d)
	passed(e, true)
	val f = passed(TB(d), true)
	val g = TB(d).on().done()
	TB(d).apply(PB::on)
	TB(d).let(PB::on)
	TB(d).run(PB::on)
}

class Fields(d: DeviceParameters) {
	val a = TB(d)
	val b = TB(d).apply { setResponsiveContentInsetEnabled(true) }
	val x: PrimaryLayout by lazy(LazyThreadSafetyMode.NONE) { val q = TB(d); q.setResponsiveContentInsetEnabled(true); q.build() }
	var y: PB? = null
	init {
	    y = TB(d)
	    y?.setResponsiveContentInsetEnabled(true)
	    val z = TB(d)
	    z.setResponsiveContentInsetEnabled(true)
	    a.setResponsiveContentInsetEnabled(true)
	    val w = TB(d); y = w
	    y?.setResponsiveContentInsetEnabled(true)
	}

	companion object {
	    @JvmStatic fun make(d: DeviceParameters) = TB(d)
	    @JvmStatic val made = TB(TODO())
	    @JvmField val made2 = TB(TODO()).setResponsiveContentInsetEnabled(true)
	    fun é(d: DeviceParameters) { /* 😀é */ TB(d).build() }
	}
}

interface If {
	fun f(d: DeviceParameters) = TB(d)
	fun g(d: DeviceParameters, b: PB = TB(d)) = b.setResponsiveContentInsetEnabled(true)
}

@JvmOverloads
fun overl(d: DeviceParameters, b: PB = TB(d).setResponsiveContentInsetEnabled(true), e: PB = TB(d)) = 1

fun strings(d: DeviceParameters) = "${TB(d).setResponsiveContentInsetEnabled(true)} ${TB(d)}"

@Suppress("ProtoLayoutPrimaryLayoutResponsive", "ProtoLayoutEdgeContentLayoutResponsive")
class Sup(d: DeviceParameters) { val a = TB(d) }

fun noinsp(d: DeviceParameters) {
	//noinspection ProtoLayoutPrimaryLayoutResponsive
	TB(d)
	TB(d) // noinspection
}

fun loops(d: DeviceParameters) {
	for (b in listOf(TB(d))) b.setResponsiveContentInsetEnabled(true)
	for (i in 1..2) { var b = TB(d); if (i == 1) continue; b.setResponsiveContentInsetEnabled(true) }
	while (true) { TB(d).setResponsiveContentInsetEnabled(true); break }
	val b = TB(d)
	do { b.setResponsiveContentInsetEnabled(true) } while (false)
	try { TB(d) } finally { TB(d).setResponsiveContentInsetEnabled(true) }.setResponsiveContentInsetEnabled(true)
	val x = try { TB(d) } catch (e: Exception) { null }
	x?.setResponsiveContentInsetEnabled(true)
	val (p, q) = TB(d) to TB(d).setResponsiveContentInsetEnabled(true)
	p.setResponsiveContentInsetEnabled(true)
}

fun argsScoped(d: DeviceParameters, on: Boolean, flag: Boolean = true) {
	val yes = true
	val copy = yes
	if (yes) TB(d).setResponsiveContentInsetEnabled(copy)
	if (!yes) else TB(d).setResponsiveContentInsetEnabled(yes)
	if (on) TB(d).setResponsiveContentInsetEnabled(yes)
	if (copy == yes) { listOf(1).forEach { TB(d).setResponsiveContentInsetEnabled(yes) } }
	TB(d).setResponsiveContentInsetEnabled(flag)
	TB(d).setResponsiveContentInsetEnabled(flag && yes)
	if (flag) TB(d).setResponsiveContentInsetEnabled(flag)
	var v: Boolean
	v = true
	TB(d).setResponsiveContentInsetEnabled(v)
	var w = false
	w = yes
	TB(d).setResponsiveContentInsetEnabled(w)
	if (on) w = true else w = true
	TB(d).setResponsiveContentInsetEnabled(w)
	val x = if (yes) true else false
	TB(d).setResponsiveContentInsetEnabled(x)
	val y: Boolean = when { else -> true }
	TB(d).setResponsiveContentInsetEnabled(y)
	run { val yes = false; TB(d).setResponsiveContentInsetEnabled(yes) }
	listOf(true).map { yes -> TB(d).setResponsiveContentInsetEnabled(yes) }
	fun inner(p: Boolean = true) { TB(d).setResponsiveContentInsetEnabled(p); TB(d).setResponsiveContentInsetEnabled(yes) }
	val fn = fun(p: Boolean) { TB(d).setResponsiveContentInsetEnabled(p) }
	val lam = { p: Boolean -> TB(d).setResponsiveContentInsetEnabled(p) }
}
