package test.pkg.others

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstrainedLayoutReference as Ref
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.VerticalAnchorable

typealias Reference = ConstrainedLayoutReference

class Refs(val a: ConstrainedLayoutReference, val b: ConstrainedLayoutReference)

fun createHorizontalChain(name: String, a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {}

fun createHorizontalChain(a: ConstrainedLayoutReference, margin: Int) {}

fun ConstraintSetScope.constrain(name: String, a: ConstrainedLayoutReference, block: ConstrainScope.() -> Unit) {}

fun VerticalAnchorable.linkTo(anchor: ConstraintLayoutBaseScope.VerticalAnchor, name: String) {}

fun VerticalAnchorable.linkTo(anchor: ConstraintLayoutBaseScope.VerticalAnchor, name: String, last: Dp) {}

fun ConstrainedLayoutReference.withChainParams(name: String) = this

fun ConstraintSetScope.own(a: Reference, b: Ref, refs: Refs, nullable: ConstrainedLayoutReference?) {
    run {
        createHorizontalChain("name", a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, 1)
        constrain(a) {
            end.linkTo(parent.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain("name", a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, "name")
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, "name", 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        a.withChainParams("name")
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(refs.a, b)
        constrain(refs.a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(refs.a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(refs.a, b)
        val a = refs.a
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(nullable!!, b)
        constrain(b) {
            start.linkTo(parent.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (nullable != null) {
            createHorizontalChain(nullable, b)
            constrain(b) {
                start.linkTo(nullable.end, 8.dp)
                Unit
            }
            Unit
        }
    }
    run {
        val c = a
        createHorizontalChain(c, b)
        constrain(c) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val c = if (a == b) a else b
        createHorizontalChain(c, b)
        constrain(c) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(`a`, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(`a`) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
}

fun ConstraintSetScope.unresolved(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    run {
        createHorizontalChain(a, missing, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, missing)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a, missing) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        nothing.createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
}
