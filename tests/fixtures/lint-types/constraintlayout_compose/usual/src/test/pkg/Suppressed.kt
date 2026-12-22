@file:Suppress("IncorrectChainMarginsUsage")

package test.pkg.suppressed

import android.annotation.SuppressLint
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

fun ConstraintSetScope.f(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    createHorizontalChain(a, b)
    constrain(a) { end.linkTo(b.start, 8.dp); Unit }
    @SuppressLint("IncorrectReferencesDeclaration") val (c, d) = createRefsFor("a")
    @Suppress("IncorrectReferencesDeclaration", "x") val (e, f) = createRefsFor("a")
    @Suppress("AndroidLintIncorrectReferencesDeclaration") val (g, h) = createRefsFor("a")
    // noinspection IncorrectReferencesDeclaration
    val (i, j) = createRefsFor("a")
    val (k, l) =
        //noinspection IncorrectReferencesDeclaration
        createRefsFor("a")
    val (m, n) = createRefsFor("a") //noinspection IncorrectReferencesDeclaration
    @Suppress("all") val (o, p) = createRefsFor("a")
    val (q, r) = @Suppress("IncorrectReferencesDeclaration") createRefsFor("a")
    // val (s, t) = createRefsFor("a")
    val s = "val (s, t) = createRefsFor(\"a\")"
    constrain(a) {
        @Suppress("IncorrectMatchParentUsage") width = Dimension.matchParent
        width = Dimension.matchParent
        centerTo(b)
        Unit
    }
    @Suppress("IncorrectMatchParentUsage")
    constrain(a) {
        width = Dimension.matchParent
        centerTo(b)
        Unit
    }
}

@SuppressLint("IncorrectReferencesDeclaration")
class X(val s: ConstraintSetScope) { fun f() { val (a, b) = s.createRefsFor("a") } }
