package test.pkg.casts

import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.Dimension
import androidx.constraintlayout.compose.Dimension as Size

// A `this` that is smart cast to a class with its own `width`.
interface Mine {
    var width: Dimension
    fun centerTo(other: Any) {}
}

fun ConstrainScope.isExpression(any: Any, button: ConstrainedLayoutReference) {
    any.apply {
        if (this is Mine) {
            width = Dimension.matchParent
            centerTo(button)
            return
        }
        width = Dimension.matchParent
        centerTo(button)
        Unit
    }
}

fun ConstrainScope.receivers(mine: Mine, button: ConstrainedLayoutReference) {
    with(mine) {
        width = Dimension.matchParent
        height = Dimension.matchParent
        centerTo(button)
        Unit
    }
    mine.run {
        height = Dimension.matchParent
        centerTo(button)
        Unit
    }
}

fun ConstrainScope.shadowed(button: ConstrainedLayoutReference, width: Dimension) {
    if (width == Dimension.matchParent) return
    centerTo(button)
}

fun ConstrainScope.locals(button: ConstrainedLayoutReference) {
    var width = Dimension.matchParent
    centerTo(button)
    width = Dimension.matchParent
    height = Size.matchParent
    height = Dimension.matchParent
    height = Dimension.Companion.matchParent
}

val ConstrainScope.height: Dimension get() = Dimension.matchParent

// The usual ways to write a set of constraints.
fun usual(set: ConstraintSet) = ConstraintSet(set) {
    val (title, button) = createRefsFor("title", "button")
    val single = createRefFor("single")
    val guideline = createGuidelineFromStart(0.5f)
    val barrier = createBottomBarrier(title, button)
    constrain(title) {
        width = Dimension.matchParent
        height = Dimension.wrapContent
        start.linkTo(guideline)
        top.linkTo(parent.top)
    }
    constrain(button) {
        top.linkTo(barrier)
        bottom.linkTo(parent.bottom)
        height = Dimension.matchParent
        width = Dimension.matchParent
    }
    constrain(single) {
        height = Dimension.matchParent
        centerVerticallyTo(title)
        centerHorizontallyTo(parent)
    }
    constrain(title, button, single) {
        width = Dimension.matchParent
        absoluteLeft.linkTo(title.absoluteRight)
        height = Dimension.matchParent
        centerVerticallyTo(parent)
        visibility = androidx.constraintlayout.compose.Visibility.Gone
    }
}

fun ConstraintSetScope.lists(references: List<ConstrainedLayoutReference>, map: Map<String, ConstrainedLayoutReference>) {
    for (reference in references) {
        constrain(reference) {
            width = Dimension.matchParent
            centerTo(references.first())
            Unit
        }
    }
    references.forEach {
        constrain(it) {
            width = Dimension.matchParent
            centerTo(references[0])
            Unit
        }
    }
    for ((_, reference) in map) {
        constrain(reference) {
            width = Dimension.matchParent
            centerTo(references[0])
            Unit
        }
    }
    val (first, second) = references
    constrain(first) {
        width = Dimension.matchParent
        centerTo(second)
        Unit
    }
}

fun elsewhere(scope: ConstraintLayoutBaseScope, reference: ConstrainedLayoutReference) {
    scope.constrain(reference) {
        width = Dimension.matchParent
        start.linkTo(reference.end)
        end.linkTo(parent.end)
    }
}
