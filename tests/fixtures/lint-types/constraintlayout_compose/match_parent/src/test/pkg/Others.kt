package test.pkg.others

import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.Dimension
import androidx.constraintlayout.compose.Dimension as Size
import androidx.constraintlayout.compose.VerticalAnchorable

// `width`, `linkTo` and `centerTo` that are not the library's.
class Box {
    var width: Dimension = Dimension.wrapContent
    var height: Dimension = Dimension.wrapContent
}

var ConstrainScope.depth: Dimension
    get() = width
    set(value) {
        width = value
    }

fun ConstrainScope.centerTo(name: String) {}

fun VerticalAnchorable.linkTo(name: String) {}

object other {
    val start = 1
}

fun Box.box(scope: ConstrainScope, button: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    scope.start.linkTo(button.start)
    with(scope) {
        width = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
}

fun ConstrainScope.box(button: ConstrainedLayoutReference) {
    with(Box()) {
        width = Dimension.matchParent
        start.linkTo(button.start)
        Unit
    }
    Box().apply {
        height = Dimension.matchParent
        centerTo(button)
        Unit
    }
}

fun ConstrainScope.locals(button: ConstrainedLayoutReference) {
    var width = Dimension.wrapContent
    width = Dimension.matchParent
    start.linkTo(button.start)
}

fun ConstrainScope.parameter(button: ConstrainedLayoutReference, height: Dimension) {
    val same = height == Dimension.matchParent
    centerTo(button)
}

fun ConstrainScope.extensions(button: ConstrainedLayoutReference) {
    run {
        width = Dimension.matchParent
        centerTo("name")
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo("name")
        Unit
    }
    run {
        depth = Dimension.matchParent
        centerTo(button)
        Unit
    }
    run {
        width = Size.matchParent
        centerTo(button)
        Unit
    }
}

fun ConstrainScope.anchors(button: ConstrainedLayoutReference) {
    run {
        val start = top
        height = Dimension.matchParent
        width = Dimension.matchParent
        start.linkTo(button.top)
        Unit
    }
    run {
        val parent = button
        width = Dimension.matchParent
        start.linkTo(parent.start)
        Unit
    }
    run {
        val top = start
        height = Dimension.matchParent
        top.linkTo(button.start)
        Unit
    }
}

fun ConstrainScope.unresolved() {
    run {
        width = Dimension.matchParent
        start.linkTo(missing)
        Unit
    }
    run {
        width = Dimension.matchParent
        centerTo(missing())
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo()
        centerTo()
        Unit
    }
    run {
        width = Dimension.matchParent
        start.linkTo(1)
        Unit
    }
}

class Holder(val scope: ConstrainScope, button: ConstrainedLayoutReference) {
    init {
        with(scope) {
            width = Dimension.matchParent
            centerTo(button)
            Unit
        }
    }

    val value = with(scope) {
        width = Dimension.matchParent
        centerTo(button)
        1
    }

    constructor(scope: ConstrainScope) : this(scope, ConstrainedLayoutReference(1))
}

@Suppress("IncorrectMatchParentUsage")
fun ConstrainScope.suppressed(button: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    centerTo(button)
}

fun ConstrainScope.suppressedStatement(button: ConstrainedLayoutReference) {
    //noinspection IncorrectMatchParentUsage
    width = Dimension.matchParent
    centerTo(button)
}
