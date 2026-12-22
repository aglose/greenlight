package test.pkg.usual

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ChainStyle
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.LayoutReference
import androidx.constraintlayout.compose.MotionScene
import androidx.constraintlayout.compose.atLeast
import androidx.constraintlayout.compose.Dimension

// The usual ways to write a chain.
val set = ConstraintSet {
    val (a, b, c) = createRefsFor("a", "b", "c")
    val chain = createHorizontalChain(a, b, c, chainStyle = ChainStyle.Packed)
    constrain(chain) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(parent.end, 8.dp)
        Unit
    }
    constrain(a) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(b.start, 8.dp)
        width = Dimension.fillToConstraints.atLeast(8.dp)
    }
    constrain(b) {
        start.linkTo(a.end)
        end.linkTo(c.start, goneMargin = 8.dp)
        width = Dimension.wrapContent
    }
    constrain(c) {
        start.linkTo(b.end, margin = 0.dp)
        end.linkTo(parent.end)
    }
}

val withParams = ConstraintSet {
    val (a, b, c) = createRefsFor("a", "b", "c")
    createHorizontalChain(a.withChainParams(startMargin = 8.dp), b, c.withChainParams(8.dp, 8.dp))
    constrain(a) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(b.start, 8.dp)
        width = Dimension.wrapContent
    }
    constrain(b) {
        start.linkTo(a.end, 8.dp)
        end.linkTo(c.start, 8.dp)
        width = Dimension.wrapContent
    }
}

val before = ConstraintSet {
    val (a, b) = createRefsFor("a", "b")
    a.withChainParams(startMargin = 8.dp)
    val other = b.withChainParams(8.dp)
    createHorizontalChain(a, b)
    constrain(a) {
        start.linkTo(parent.start, 8.dp)
        width = Dimension.wrapContent
    }
    constrain(b) {
        start.linkTo(a.end, 8.dp)
        width = Dimension.wrapContent
    }
}

val lists = ConstraintSet {
    val refs = List(3) { createRefFor(it) }
    val (a, b) = createRefsFor("a", "b")
    val (c, d) = refs
    createHorizontalChain(elements = refs.toTypedArray(), chainStyle = ChainStyle.Spread)
    createHorizontalChain(a, *refs.toTypedArray(), b)
    createHorizontalChain(c, d)
    constrain(a) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(b.start, 8.dp)
        width = Dimension.wrapContent
    }
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        width = Dimension.wrapContent
    }
}

val scene = MotionScene {
    val (a, b) = createRefsFor("a", "b")
    val start = constraintSet {
        createVerticalChain(a, b)
        constrain(a) {
            top.linkTo(parent.top, 8.dp)
            bottom.linkTo(b.top)
            height = Dimension.wrapContent
        }
    }
    defaultTransition(start, start)
}

interface Mine {
    fun createHorizontalChain(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {}
}

// Another type by a cast, and another variable of the name.
fun ConstraintSetScope.casts(any: Any, a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, r: LayoutReference) {
    any.apply {
        if (this is Mine) {
            createHorizontalChain(a, b)
        }
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    if (r is ConstrainedLayoutReference) {
        createHorizontalChain(r, b)
        constrain(r) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
    }
    createHorizontalChain(r, b)
    createHorizontalChain(r as ConstrainedLayoutReference, b)
    constrain(r) {
        end.linkTo(b.start, 8.dp)
        Unit
    }
    constrain(b) {
        start.linkTo(r.end, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.shadowed(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    run {
        val a = createRefFor("other")
        createHorizontalChain(a, b)
        constrain(a) {
            val b = parent
            end.linkTo(b.start, 8.dp)
            Unit
        }
        run {
            val a = createRefFor("third")
            a.withChainParams()
        }
        Unit
    }
    run {
        val start = parent
        createHorizontalChain(a, b)
        constrain(a) {
            val end = createRefFor("other").end
            Unit
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
}

fun androidx.constraintlayout.compose.ConstrainedLayoutReference.linkTo(a: Any, b: Any) {}
