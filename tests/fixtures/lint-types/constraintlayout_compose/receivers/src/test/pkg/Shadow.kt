package test.pkg.shadow

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

typealias Make = (String) -> Refs

class HasLambda {
    val createRefsFor: (String) -> Refs = { Refs(listOf(it)) }
    val linkTo: (Any, Dp) -> Unit = { _, _ -> }
}

class Invocable {
    operator fun invoke(s: String): Refs = Refs(listOf(s))
}

class HasInvocable {
    val createRefsFor = Invocable()
}

fun ConstraintSetScope.localLambda() {
    val createRefsFor = { id: String -> Refs(listOf(id)) }
    val (a, b) = createRefsFor("a")
    val (c, d) = this.createRefsFor("a")
}

fun ConstraintSetScope.parameterLambda(createRefsFor: (String) -> Refs) {
    val (a, b) = createRefsFor("a")
}

fun ConstraintSetScope.aliasLambda(createRefsFor: Make) {
    val (a, b) = createRefsFor("a")
}

fun ConstraintSetScope.localInvocable() {
    val createRefsFor = Invocable()
    val (a, b) = createRefsFor("a")
    run {
        val (c, d) = createRefsFor("a")
    }
}

fun ConstraintSetScope.memberLambda() {
    with(HasLambda()) {
        val (a, b) = createRefsFor("a")
    }
    with(HasInvocable()) {
        val (a, b) = createRefsFor("a")
    }
    HasLambda().run {
        val (a, b) = createRefsFor("a")
    }
}

class Outer {
    fun createRefsFor(vararg ids: Any) = Refs(ids.toList())
    val width = Dimension.wrapContent

    fun ConstraintSetScope.member() {
        val (a, b) = createRefsFor("a")
        val (c, d) = this@Outer.createRefsFor("a")
        run {
            val (e, f) = createRefsFor("a")
        }
    }

    inner class In {
        fun ConstraintSetScope.member() {
            val (a, b) = createRefsFor("a")
        }
        fun own() {
            val (a, b) = createRefsFor("a")
        }
    }

    fun ConstrainScope.box(ref: ConstrainedLayoutReference) {
        width = Dimension.matchParent
        centerTo(ref)
    }

    fun box(scope: ConstrainScope, ref: ConstrainedLayoutReference) {
        val x = width == Dimension.matchParent
        scope.centerTo(ref)
        with(scope) {
            val y = width == Dimension.matchParent
            centerTo(ref)
            Unit
        }
    }
}

object Global {
    fun createRefsFor(vararg ids: Any) = Refs(ids.toList())
}

fun ConstraintSetScope.inObject() {
    Global.apply {
        val (a, b) = createRefsFor("a")
    }
    object {
        fun createRefsFor(vararg ids: Any) = Refs(ids.toList())
        fun f() {
            val (a, b) = createRefsFor("a")
        }
    }.f()
    val (a, b) = Global.createRefsFor("a")
}

fun ConstrainScope.names(ref: ConstrainedLayoutReference, sizes: List<Pair<Dimension, Dimension>>, one: List<Dimension>) {
    centerTo(ref)
    one.forEach { width ->
        val x = width == Dimension.matchParent
        centerTo(ref)
        Unit
    }
    sizes.forEach { (width, height) ->
        val x = width == Dimension.matchParent
        val y = height == Dimension.matchParent
        centerTo(ref)
        Unit
    }
    for (width in one) {
        val x = width == Dimension.matchParent
        centerTo(ref)
    }
    for ((width, height) in sizes) {
        val x = width == Dimension.matchParent
        centerTo(ref)
    }
    run {
        val (width, height) = sizes[0]
        val x = width == Dimension.matchParent
        centerTo(ref)
        Unit
    }
    when (val width = one[0]) {
        is Dimension.Coercible -> run {
            val x = width == Dimension.matchParent
            centerTo(ref)
            Unit
        }
        else -> {}
    }
    val f = fun(width: Dimension) {
        val x = width == Dimension.matchParent
        centerTo(ref)
    }
    val o = object {
        var width = Dimension.wrapContent
        fun f() {
            width = Dimension.matchParent
            centerTo(ref)
        }
    }
    class L {
        var width = Dimension.wrapContent
        init {
            width = Dimension.matchParent
            centerTo(ref)
        }
        fun ConstrainScope.g() {
            width = Dimension.matchParent
            centerTo(ref)
        }
    }
    try {
    } catch (width: Exception) {
        val x = width == Dimension.matchParent
        centerTo(ref)
    }
}

var ConstrainScope.width: Dimension
    get() = Dimension.wrapContent
    set(value) {}

fun ConstrainScope.extension(ref: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    centerTo(ref)
    val centerTo = { r: ConstrainedLayoutReference -> }
    run {
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
}

fun ConstrainScope.localCenter(ref: ConstrainedLayoutReference, centerTo: (ConstrainedLayoutReference) -> Unit) {
    width = Dimension.matchParent
    centerTo(ref)
}

fun ConstrainScope.localLink(ref: ConstrainedLayoutReference, linkTo: VerticalAnchorable.(ConstraintLayoutBaseScope.VerticalAnchor) -> Unit) {
    width = Dimension.matchParent
    start.linkTo(ref.start)
}

fun ConstrainScope.localLink2(ref: ConstrainedLayoutReference) {
    fun VerticalAnchorable.linkTo(a: ConstraintLayoutBaseScope.VerticalAnchor) {}
    width = Dimension.matchParent
    start.linkTo(ref.start)
}

fun ConstrainScope.dimension(ref: ConstrainedLayoutReference) {
    val Dimension = object { val matchParent = androidx.constraintlayout.compose.Dimension.wrapContent }
    width = Dimension.matchParent
    centerTo(ref)
}

fun ConstraintSetScope.chainNames(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, createHorizontalChain: (ConstrainedLayoutReference, ConstrainedLayoutReference) -> Unit) {
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.constrainName(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, constrain: (ConstrainedLayoutReference, ConstrainScope.() -> Unit) -> Unit) {
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.linkToName(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, linkTo: VerticalAnchorable.(ConstraintLayoutBaseScope.VerticalAnchor, Dp) -> Unit) {
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.localConstrain(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    fun constrain(r: ConstrainedLayoutReference, block: ConstrainScope.() -> Unit) {}
    fun createHorizontalChain(vararg r: ConstrainedLayoutReference) {}
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.localConstrainNotScope(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    fun constrain(r: ConstrainedLayoutReference, block: (ConstrainScope) -> Unit) {}
    createHorizontalChain(a, b)
    constrain(a) {
        it.end.linkTo(b.start, 8.dp)
        Unit
    }
    constrain(a) { end ->
        end.end.linkTo(b.start, 8.dp)
        Unit
    }
}
