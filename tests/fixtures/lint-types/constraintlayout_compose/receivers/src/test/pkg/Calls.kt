package test.pkg.calls

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

// Overloads, generics and conversions of what a call takes.
class Ref2(val r: ConstrainedLayoutReference) { operator fun invoke() = r }
operator fun ConstrainedLayoutReference.invoke(): ConstrainedLayoutReference = this
operator fun ConstraintSetScope.plus(s: String): String = s
operator fun Any.component3(): ConstrainedLayoutReference = TODO()

fun ConstrainScope.centerTo(other: LayoutReference, unused: Int = 0) {}
fun <T> VerticalAnchorable.linkTo(anchor: T, margin: T, last: T) {}
fun HorizontalAnchorable.linkTo(vararg anchors: ConstraintLayoutBaseScope.HorizontalAnchor) {}
fun ConstraintLayoutBaseScope.createHorizontalChain(refs: List<LayoutReference>) = 1
infix fun ConstraintLayoutBaseScope.createVerticalChain(ref: LayoutReference) = 1

fun ConstrainScope.overloads(ref: ConstrainedLayoutReference, layout: LayoutReference, any: Any, h: HorizontalChainReference) {
    run { width = Dimension.matchParent; centerTo(layout); Unit }
    run { width = Dimension.matchParent; centerTo(ref); Unit }
    run { width = Dimension.matchParent; centerTo(any); Unit }
    run { width = Dimension.matchParent; start.linkTo(1, 2, 3); Unit }
    run { width = Dimension.matchParent; start.linkTo(h.start, 1.dp, 2.dp); Unit }
    run { height = Dimension.matchParent; top.linkTo(ref.top, ref.bottom); Unit }
    run { height = Dimension.matchParent; top.linkTo(ref.top); Unit }
    run { height = Dimension.matchParent; top.linkTo(); Unit }
    run { height = Dimension.matchParent; top linkTo ref.top; Unit }
    run { height = Dimension.matchParent; bottom.linkTo(ref.start); Unit }
    run { width = Dimension.matchParent; start.linkTo(ref.start, margin = "a"); Unit }
    run { width = Dimension.matchParent; start.linkTo(ref.start, nothing = 1.dp); Unit }
    run { width = Dimension.matchParent; centerTo(); Unit }
    run { width = Dimension.matchParent; centerTo(ref, 1, 2); Unit }
    run { width = Dimension.matchParent; centerTo(null); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo(null); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo("a"); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo(ref, "a"); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo(layout); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo(any); Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo { }; Unit }
    run { width = Dimension.matchParent; centerHorizontallyTo(any as ConstrainedLayoutReference); Unit }
    run { width = Dimension.matchParent; if (any is ConstrainedLayoutReference) centerHorizontallyTo(any); Unit }
}

fun ConstraintSetScope.chainOverloads(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, n: ConstrainedLayoutReference?, any: Any) {
    run { createHorizontalChain(a, b, style = 1); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b, chainStyle = "a"); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b, "a"); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, n, b); constrain(a) { end.linkTo(n.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b, any); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b, null); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b) { }; constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(listOf(a, b)); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a(), b); constrain(b) { end.linkTo(parent.end, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b, elements = arrayOf(a)); constrain(a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start, "a"); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start, 8.dp, 8.dp, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start, 8); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start, margin = 8.dp, margin = 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start) { }; Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { end.linkTo(b.start, null); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a, 1) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a, b, a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a, block = 1) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a, { end.linkTo(b.start, 8.dp); Unit }) { Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a) { x -> end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(a, null) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(*arrayOf(a)) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { createHorizontalChain(a, b); constrain(*arrayOf(b), a) { end.linkTo(b.start, 8.dp); Unit }; Unit }
    run { this createVerticalChain a; constrain(a) { top.linkTo(parent.top, 8.dp); Unit }; Unit }
    run { createVerticalChain(a); constrain(a) { top.linkTo(parent.top, 8.dp); Unit }; Unit }
}

fun ConstraintSetScope.refsForms(s: String, any: Any) {
    val (a, b) = createRefsFor("a", null)
    val (c, d) = createRefsFor(id = "a")
    val (e, f) = createRefsFor(ids = "a")
    val (g, h) = createRefsFor(ids = *arrayOf("a"))
    val (i, j) = createRefsFor(ids = ["a"])
    val (k, l) = createRefsFor("a") { }
    val (m, n) = createRefsFor<String>("a")
    val (o, p) = createRefsFor(this + "a")
    val (q, r) = createRefsFor("a" as Any)
    val (t, u) = createRefsFor("a" as? String)
    val (v, w) = createRefsFor(s.also { })
    val (x, y) = createRefsFor(s, if (any is String) any else return)
    val (z, aa, bb) = createRefsFor(s, any.toString(), any as? String ?: "x", "$any")
    val (cc, dd) = createRefFor("a") to createRefsFor("b")
    val (ee, ff) = arrayOf(createRefsFor("b"), 1)
    val gg = listOf(1).map { val (hh, ii) = createRefsFor("b"); hh }
    val (jj, kk, ll) = createRefsFor("b", "c")
    val (mm: ConstrainedLayoutReference) = createRefsFor("b", "c")
}

// Not the declared scope: another receiver of the same shape.
fun interface Builder { fun ConstraintSetScope.build() }
fun set(b: Builder) {}
fun use() {
    set { val (a, b) = createRefsFor("a") }
    set(Builder { val (a, b) = createRefsFor("a") })
    ConstraintSet(description = { val (a, b) = createRefsFor("a") })
    ConstraintSet({ val (a, b) = createRefsFor("a") })
    ConstraintSet(ConstraintSet { }) { val (a, b) = createRefsFor("a") }
    ConstraintSet("{}") { val (a, b) = createRefsFor("a") }
    val block: ConstraintSetScope.() -> Unit = { val (a, b) = createRefsFor("a") }
    val block2: (ConstraintSetScope) -> Unit = { val (a, b) = it.createRefsFor("a") }
    val block3 = { s: ConstraintSetScope -> val (a, b) = s.createRefsFor("a") }
    val block4: suspend ConstraintSetScope.(Int) -> Unit = { val (a, b) = createRefsFor("a$it") }
    val pick = ConstraintSetScope::createRefsFor
    MotionScene { val (a, b) = createRefsFor("a"); constraintSet { createRefsFor("a", "b") }; constraintSet("n") { val (c, d) = createRefsFor("a", "b", "c") } }
    MotionScene { addConstraintSet(ConstraintSet { val (c, d) = createRefsFor("a") }) }
    MotionScene { val (a, b) = createRefsFor("a"); transition(from = constraintSet { }, to = constraintSet { val (c, d) = createRefsFor("a") }) { keyAttributes(a) { frame(1) { } } } }
}
