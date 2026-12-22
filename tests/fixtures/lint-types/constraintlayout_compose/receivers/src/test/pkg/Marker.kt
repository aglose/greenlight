package test.pkg.marker

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.LayoutScopeMarker
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

@DslMarker annotation class Mark

@Mark class A { fun createRefsFor(vararg s: Any): Pair<Any, Any> = 1 to 1 }
@Mark class B { var width: Dimension = Dimension.wrapContent }
@LayoutScopeMarker class C { fun createHorizontalChain(vararg a: ConstrainedLayoutReference) {} }
fun a(f: A.() -> Unit) {}
fun b(f: B.() -> Unit) {}
fun c(f: C.() -> Unit) {}

fun ConstraintSetScope.f(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    constrain(a) {
        val (x, y) = createRefsFor("a")
        createHorizontalChain(a, b)
        constrain(a) { end.linkTo(b.start, 8.dp); Unit }
        constrain(b) {
            width = Dimension.matchParent
            centerTo(a)
            Unit
        }
        Unit
    }
    a { b { val (x, y) = createRefsFor("a") } }
    b { val (x, y) = createRefsFor("a") }
    c {
        val (x, y) = createRefsFor("a")
        createHorizontalChain(a, b)
        constrain(a) { end.linkTo(b.start, 8.dp); Unit }
        Unit
    }
    constrain(a) {
        b { width = Dimension.matchParent; centerTo(b); Unit }
        a { width = Dimension.matchParent; centerTo(b); Unit }
        c { width = Dimension.matchParent; centerTo(b); Unit }
        createRefFor("a").apply { width = Dimension.matchParent; centerTo(b); Unit }
        parent.run { width = Dimension.matchParent; start.linkTo(b.start); Unit }
        b.run { width = Dimension.matchParent; start.linkTo(end); Unit }
        b.run { width = Dimension.matchParent; this@constrain.start.linkTo(end); Unit }
        with(start) { width = Dimension.matchParent; linkTo(b.start); centerTo(b); Unit }
    }
}

@Composable
fun Nested() {
    ConstraintLayout {
        val (a, b) = createRefs()
        Column(Modifier.constrainAs(a) { width = Dimension.matchParent; centerTo(b); Unit }) {
            Box(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) {
                val (c, d) = createRefs()
                createHorizontalChain(a, b)
                constrain(a) { end.linkTo(b.start, 8.dp); Unit }
                ConstraintLayout(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) {
                    createHorizontalChain(a, b)
                    constrain(a) { end.linkTo(b.start, 8.dp); Unit }
                    val s = ConstraintSet { val (x, y) = createRefsFor("a"); createHorizontalChain(a, b); constrain(b) { start.linkTo(a.end, 8.dp); Unit }; Unit }
                }
                ConstraintLayout(Modifier, 1) { Box(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) }
                ConstraintLayout(optimizationLevel = 1, modifier = Modifier) { Box(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) }
                ConstraintLayout(modifier = Modifier, constraintSet = ConstraintSet { val (x, y) = createRefsFor("a") }) { Box(Modifier) }
                ConstraintLayout(modifier = Modifier, animateChanges = true) { Box(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) }
                ConstraintLayout(modifier = Modifier, content = { Box(Modifier.constrainAs(b) { width = Dimension.matchParent; centerTo(a); Unit }) })
            }
        }
    }
}

// The project's own of the same shape, one of them chosen by its named arguments.
class Own { val width = 1 ; fun ConstrainScope.go(o: ConstrainedLayoutReference) { width = Dimension.matchParent; centerTo(o) } }
fun layout(modifier: Int = 0, content: Own.() -> Unit) {}
fun layout(set: Any, modifier: Int = 0, content: ConstrainScope.() -> Unit) {}
fun layout2(modifier: Int = 0, content: ConstrainScope.() -> Unit) {}
fun layout2(set: Any, modifier: Int = 0, content: Own.() -> Unit) {}
fun ConstrainScope.g(o: ConstrainedLayoutReference) {
    layout(modifier = 1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout(1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout("1", modifier = 1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout(modifier = 1, set = 1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout2(modifier = 1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout2("1") { width = Dimension.matchParent; centerTo(o); Unit }
    layout2(modifier = 1, set = 1) { width = Dimension.matchParent; centerTo(o); Unit }
    layout2(modifier = 1, content = { width = Dimension.matchParent; centerTo(o); Unit })
    layout2(content = { width = Dimension.matchParent; centerTo(o); Unit })
    layout2 { width = Dimension.matchParent; centerTo(o); Unit }
}
