package test.pkg

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.Dimension

// Which block a chain or an assignment is in.
fun ConstraintSetScope.chains(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, x: Int) {
    val inObject = object {
        val chain = createHorizontalChain(a, b)
    }
    val inSuper = object : Open(createHorizontalChain(a, b)) {}
    val inDelegate = object : Base by Impl(createHorizontalChain(a, b)) {}
    class Local(val any: Any = createHorizontalChain(a, b)) {
        val chain = createHorizontalChain(a, b)

        constructor(i: Int) : this(createHorizontalChain(a, b)) {
            constrain(a) {
                end.linkTo(b.start, 8.dp)
                Unit
            }
        }

        val getter get() = createHorizontalChain(a, b)
    }
    fun inDefault(any: Any = createHorizontalChain(a, b)) {}
    fun inBody() = createHorizontalChain(a, b)
    val inAnonymous = fun() = createHorizontalChain(a, b)
    val inLambda = { createHorizontalChain(a, b) }
    val inString = "${createHorizontalChain(a, b)}"
    val inParens = (createHorizontalChain(a, b))
    val inCall = listOf(createHorizontalChain(a, b))
    val inIf = if (x == 1) createHorizontalChain(a, b) else null
    val inElse = if (x == 1) null else createHorizontalChain(a, b)
    val inIfBlock = if (x == 1) { createHorizontalChain(a, b) } else null
    val inWhen = when (x) { 1 -> createHorizontalChain(a, b) else -> null }
    val inWhenBlock = when (x) { 1 -> { createHorizontalChain(a, b) } else -> null }
    val inElvis = null ?: createHorizontalChain(a, b)
    val inElvisLeft = createHorizontalChain(a, b) ?: null
    val inTry = try { createHorizontalChain(a, b) } finally { }
    val inInfix = 1 to createHorizontalChain(a, b)
    val inCast = createHorizontalChain(a, b) as Any
    val inChain = createHorizontalChain(a, b).hashCode()
    val byLazy by lazy { createHorizontalChain(a, b) }
    val by by lazyOf(createHorizontalChain(a, b))
    if (x == 1) createHorizontalChain(a, b) else createHorizontalChain(a, b)
    for (i in 0..1) createHorizontalChain(a, b)
    while (x == 1) createHorizontalChain(a, b)
    do createHorizontalChain(a, b) while (x == 1)
    when (x) {
        1 -> createHorizontalChain(a, b)
    }
    constrain(a) {
        createHorizontalChain(a, b)
        end.linkTo(b.start, 8.dp)
        Unit
    }
    return createHorizontalChain(a, b).let { }
}

class Members(val scope: ConstraintSetScope, a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    init {
        scope.createHorizontalChain(a, b)
        with(scope) {
            constrain(a) {
                end.linkTo(b.start, 8.dp)
                Unit
            }
        }
    }

    val chain = scope.run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        1
    }
}

fun ConstrainScope.assignments(button: ConstrainedLayoutReference, x: Int) {
    @Suppress("X") width = Dimension.matchParent
    width = @Suppress("X") Dimension.matchParent
    label@ height = Dimension.matchParent
    (width) = Dimension.matchParent
    if (x == 1) width = Dimension.matchParent else height = Dimension.matchParent
    for (i in 0..1) width = Dimension.matchParent
    while (x == 1) width = Dimension.matchParent
    do width = Dimension.matchParent while (x == 1)
    val lambda = { width = Dimension.matchParent }
    val equal = object { val x = width == Dimension.matchParent }
    fun inBody() = width == Dimension.matchParent
    fun inBlock() { width = Dimension.matchParent }
    if (width == Dimension.matchParent && height == Dimension.matchParent) return
    val both = width == Dimension.matchParent || x == 1
    val within = x in listOf(1).filter { width == Dimension.matchParent }
    val string = "${width == Dimension.matchParent}"
    while (width == Dimension.matchParent) {}
    when {
        width == Dimension.matchParent -> {}
    }
    when (x) {
        1 -> width = Dimension.matchParent
        2 -> { width = Dimension.matchParent }
        else -> width = Dimension.matchParent
    }
    centerTo(button)
}
