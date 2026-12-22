package test.pkg

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.Dimension

fun ConstrainScope.horizontal(button: ConstrainedLayoutReference, anchor: ConstraintLayoutBaseScope.VerticalAnchor, id: Int) {
    run {
        width = Dimension.matchParent
        start.linkTo(parent.start)
        end.linkTo(parent.end)
        centerTo(parent)
        centerHorizontallyTo(parent)
        top.linkTo(button.bottom)
        bottom.linkTo(button.bottom)
        centerVerticallyTo(button)
        baseline.linkTo(button.baseline)
        centerAround(button.end)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(parent.end)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(parent.absoluteLeft)
        Unit
    }
    run {
        width = Dimension.matchParent
        end.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        absoluteLeft.linkTo(parent.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        absoluteRight.linkTo(parent.absoluteRight)
        absoluteLeft.linkTo(parent.absoluteLeft)
        Unit
    }
    run {
        width = Dimension.matchParent
        absoluteRight.linkTo(parent.end)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(anchor)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(anchor = parent.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(margin = 8.dp, anchor = parent.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(parent.start, margin = 8.dp)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(parent.end, margin = 8.dp)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo((parent.start))
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(parent .start)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(
            parent
                .start
        )
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(/* the start */ parent.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(this@horizontal.parent.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        this@horizontal.start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        (start).linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        (start.linkTo(button.start))
        Unit
    }
    run {
        width = Dimension.matchParent
        start?.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        start
            .linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerTo(button)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerHorizontallyTo(button)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerHorizontallyTo(parent, 0.2f)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerHorizontallyTo(bias = 0.2f, other = parent)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerHorizontallyTo(this@horizontal.parent)
        Unit
    }
    run {
        width = Dimension.matchParent
        this@horizontal.centerTo(button)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerVerticallyTo(button)
        Unit
    }
    run {
        width = Dimension.matchParent
        linkTo(button.start, button.end)
        Unit
    }
    run {
        start.linkTo(button.start)
        width = Dimension.matchParent
    }
    run {
        start.linkTo(button.start)
        width = Dimension.matchParent
        width = Dimension.matchParent
    }
    run {
        width = Dimension.matchParent
        if (id > 1) start.linkTo(button.start)
        Unit
    }
    run {
        if (id > 1) width = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        if (id > 1) {
            width = Dimension.matchParent
        }
        start.linkTo(button.start)
        Unit
    }
    run {
        if (id > 1) {
            width = Dimension.matchParent
            start.linkTo(button.start)
        } else {
            centerTo(button)
            width = Dimension.matchParent
        }
        Unit
    }
    run {
        when (id) {
            1 -> {
                width = Dimension.matchParent
                centerTo(parent)
            }
            2 -> width = Dimension.matchParent
            else -> {}
        }
        start.linkTo(button.start)
        Unit
    }
    run {
        when (id) {
            1 -> {
                width = Dimension.matchParent
                centerTo(button)
            }
            else -> {}
        }
        Unit
    }
    run {
        for (i in 0..id) {
            width = Dimension.matchParent
            centerTo(button)
        }
        while (id > 1) {
            width = Dimension.matchParent
            centerTo(button)
        }
        do {
            width = Dimension.matchParent
            centerTo(button)
        } while (id > 1)
        try {
            width = Dimension.matchParent
            centerTo(button)
        } catch (e: Exception) {
            width = Dimension.matchParent
            centerTo(button)
        } finally {
            width = Dimension.matchParent
            centerTo(button)
        }
    }
    run {
        label@ width = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        label@ start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        @Suppress("X") start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent
        val linked = start.linkTo(button.start)
        Unit
    }
    run {
        this@horizontal.width = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = (Dimension.matchParent)
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension .matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.Companion.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = androidx.constraintlayout.compose.Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.fillToConstraints
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.percent(1f)
        start.linkTo(button.start)
        Unit
    }
    run {
        width = if (id > 1) Dimension.matchParent else Dimension.wrapContent
        start.linkTo(button.start)
        Unit
    }
    run {
        val full = width == Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        if (width == Dimension.matchParent) start.linkTo(button.start)
        start.linkTo(button.start)
        Unit
    }
    run {
        if (width === Dimension.matchParent) start.linkTo(button.start)
        if (width != Dimension.matchParent) start.linkTo(button.start)
        val pair = width to Dimension.matchParent
        val swapped = Dimension.matchParent == width
        start.linkTo(button.start)
        Unit
    }
    run {
        `width` = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    run {
        width = Dimension.matchParent;start.linkTo(button.start);Unit
    }
}

fun ConstrainScope.vertical(button: ConstrainedLayoutReference) {
    run {
        height = Dimension.matchParent
        top.linkTo(parent.top)
        bottom.linkTo(parent.bottom)
        centerTo(parent)
        centerVerticallyTo(parent)
        start.linkTo(button.end)
        centerHorizontallyTo(button)
        baseline.linkTo(button.baseline)
        centerAround(button.top)
        Unit
    }
    run {
        height = Dimension.matchParent
        top.linkTo(parent.bottom)
        Unit
    }
    run {
        height = Dimension.matchParent
        bottom.linkTo(button.top)
        Unit
    }
    run {
        height = Dimension.matchParent
        centerTo(button)
        Unit
    }
    run {
        height = Dimension.matchParent
        centerVerticallyTo(button)
        Unit
    }
    run {
        height = Dimension.matchParent
        width = Dimension.matchParent
        centerTo(button)
        Unit
    }
    run {
        height = Dimension.matchParent
        width = Dimension.matchParent
        top.linkTo(button.bottom)
        Unit
    }
}

fun ConstrainScope.body(button: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    start.linkTo(button.start)
}

fun ConstrainScope.last(button: ConstrainedLayoutReference) {
    start.linkTo(button.start)
    width = Dimension.matchParent
}

fun ConstrainScope.only(button: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    if (start == end) return
    centerTo(button)
}

fun ConstrainScope.isFull(button: ConstrainedLayoutReference): Boolean = width == Dimension.matchParent

fun ConstrainScope.isFullAfter(button: ConstrainedLayoutReference): Boolean {
    start.linkTo(button.start)
    return width == Dimension.matchParent
}

val ConstrainScope.link: Unit
    get() {
        width = Dimension.matchParent
        centerTo(createRef())
    }

fun createRef(): ConstrainedLayoutReference = ConstrainedLayoutReference("a")

val set = ConstraintSet {
    val (text, button) = createRefsFor("text", "button")
    constrain(text) {
        width = Dimension.matchParent
        start.linkTo(button.start)
    }
    constrain(text) {
        width = Dimension.matchParent
        start.linkTo(button.start)
        end.linkTo(parent.end)
    }
    constrain(text) {
        start.linkTo(button.start)
        end.linkTo(parent.end)
        width = Dimension.matchParent
    }
    constrain(text) {
        start.linkTo(button.start)
        end.linkTo(parent.end)
        width = Dimension.matchParent
        height = Dimension.wrapContent
    }
    constrain(text, button) {
        centerHorizontallyTo(text)
        width = Dimension.matchParent
        height = Dimension.wrapContent
    }
}
