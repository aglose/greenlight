package test.pkg.crlf

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

fun ConstraintSetScope.f(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    /* é€😀 */ val (c, d) = createRefsFor("é")
    /* 😀 */ createHorizontalChain(a, b)
    constrain(a) {
        /* é */ width = Dimension.matchParent
        end.linkTo(b.start,
            8.dp)
        Unit
    }
}
