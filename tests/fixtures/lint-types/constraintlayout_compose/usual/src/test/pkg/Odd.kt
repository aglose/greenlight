package test.pkg.odd

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*
import androidx.constraintlayout.compose.ConstraintSetScope as Scope

private fun Scope.formatting(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    val
        (c, d)
        =
        this
            . createRefsFor (
                "a" // one
                , /* two */ "b", "c")
    val (e, f,) = createRefsFor("a", "b", "c",)
    val(g,h)=createRefsFor("a");val(i,j)=createRefsFor("b")
	val (k, l) = createRefsFor("tab")
    createHorizontalChain(
        // the first
        a,
        /* the second */ b /* after */,
    )
    constrain(
        a, // x
    ) {
        // comment
        end
            .linkTo(b.start, 8.dp)
        width
            = Dimension.matchParent
        height = Dimension
            .matchParent
        height = /* x */ Dimension.matchParent // y
        top.linkTo(b.bottom)
        end . linkTo ( b.start , 8.dp )
        // last
    }
    constrain(b) {
        start.linkTo(
            // which
            a.end,
            // how far
            margin = 8.dp,
        )
        Unit
        // trailing
    }
}

fun Scope.positionsOfNames(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    /* é */ createVerticalChain(/* 😀 */ a, /* é */ b)
    constrain(a) { bottom.linkTo(b.top, 8.dp); /* 😀 */ height = Dimension.matchParent; centerVerticallyTo(b); Unit }
    constrain(b) { top.linkTo(a.bottom, goneMargin = 8.dp); Unit }
}

fun Scope.empty(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    createHorizontalChain()
    createHorizontalChain(a)
    constrain(a) {}
    constrain(a) { ; }
    constrain(a) { end.linkTo(parent.end, 8.dp);; }
    constrain(a) { end.linkTo(parent.end, 8.dp); val x = 1 }
    constrain { }
}

fun Scope.neighbours(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, c: ConstrainedLayoutReference) {
    createHorizontalChain(a, b, c)
    constrain(b) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(a.start, 8.dp)
        absoluteLeft.linkTo(c.absoluteRight, 8.dp)
        top.linkTo(a.top, 8.dp)
        Unit
    }
    constrain(a) {
        linkTo(parent.start, b.start, 8.dp, 8.dp)
        start.linkTo(a.end, 8.dp)
        Unit
    }
    constrain(c) {
        this.end.linkTo(parent.end, 8.dp)
        if (a == b) end.linkTo(parent.end, 8.dp)
        run { end.linkTo(parent.end, 8.dp); Unit }
        end.linkTo(parent.end, 8.dp).also { }
        val x = end.linkTo(parent.end, 8.dp)
        Unit
    }
}

fun Scope.margins(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, m: Dp?) {
    val margin = 8.dp
    createHorizontalChain(a, b)
    constrain(b) {
        start.linkTo(a.end, m ?: 0.dp)
        end.linkTo(anchor = parent.end, goneMargin = margin)
        Unit
    }
    a.withChainParams().also { }
    a.toString().also { a.withChainParams() }
    constrain(a) { start.linkTo(parent.start, margin); Unit }
}

fun Scope.params(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, x: Boolean) {
    if (x) a.withChainParams()
    listOf(1).forEach { b.withChainParams() }
    createHorizontalChain(a, b)
    constrain(a) { end.linkTo(b.start, 8.dp); Unit }
    constrain(b) { start.linkTo(a.end, 8.dp); Unit }
}

fun Scope.params2(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, x: Boolean) {
    val chain = createHorizontalChain(a, b)
    (a).withChainParams()
    listOf(a.withChainParams())
    b.apply { withChainParams() }
    constrain(a) { end.linkTo(b.start, 8.dp); Unit }
    constrain(b) { start.linkTo(a.end, 8.dp); Unit }
    fun local() = a.withChainParams()
}

fun Scope.params3(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, x: Boolean) {
    val chain = createHorizontalChain(a, b)
    listOf(1).let { a.withChainParams() }
    if (x) { println(b.withChainParams()) }
    constrain(a) { end.linkTo(b.start, 8.dp); Unit }
    constrain(b) { start.linkTo(a.end, 8.dp); Unit }
}
