package test.pkg.obtained

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintSetScope

// Where the references come from: their type is what the variable's is.
fun <X> id(x: X): X = x

fun ConstraintSetScope.listParam(refs: List<ConstrainedLayoutReference>) {
    val (c, d) = refs
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.first(refs: List<ConstrainedLayoutReference>) {
    val c = refs.first()
    val d = refs.last()
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.index(refs: List<ConstrainedLayoutReference>) {
    val c = refs[0]
    val d = refs[1]
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.built() {
    val refs = List(3) { createRefFor(it) }
    val c = refs[0]
    val d = refs[1]
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.builtDestructured() {
    val refs = List(3) { createRefFor(it) }
    val (c, d) = refs
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.listOfRefs() {
    val refs = listOf(createRefFor(1), createRefFor(2))
    val (c, d) = refs
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.map() {
    val refs = listOf(1, 2).map { createRefFor(it) }
    val c = refs[0]
    val d = refs[1]
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.pairs() {
    val (c, d) = createRefFor(1) to createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.nullable(n: ConstrainedLayoutReference?) {
    val c = n ?: return
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.nullableCast(n: ConstrainedLayoutReference?) {
    val c = n!!
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.ifs(n: Int) {
    val c = if (n == 1) createRefFor(1) else createRefFor(2)
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.runs() {
    val c = run { createRefFor(1) }
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.alsos() {
    val c = createRefFor(1).also { }
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.lazies() {
    val c by lazy { createRefFor(1) }
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.typed() {
    val c: ConstrainedLayoutReference = createRefFor(1)
    val d: ConstrainedLayoutReference = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.late() {
    lateinit var c: ConstrainedLayoutReference
    c = createRefFor(1)
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.asAny(any: Any) {
    val c = any as ConstrainedLayoutReference
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.cast(c: Any, d: ConstrainedLayoutReference) {
    if (c !is ConstrainedLayoutReference) return
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.generic() {
    val c = id(createRefFor(1))
    val d = createRefFor(2)
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.array(refs: Array<ConstrainedLayoutReference>) {
    val (c, d) = refs
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.arrayIndex(refs: Array<ConstrainedLayoutReference>) {
    val c = refs[0]
    val d = refs[1]
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun <T : ConstrainedLayoutReference> ConstraintSetScope.tparam(c: T, d: T) {
    Unit
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.outList(refs: List<out ConstrainedLayoutReference>) {
    val c = refs[0]
    val d = refs[1]
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.mutable(refs: MutableMap<String, ConstrainedLayoutReference>) {
    val c = refs.getValue("a")
    val d = refs["b"]!!
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.scoped() {
    val c = with(this) { createRefFor(1) }
    val d = let { it.createRefFor(2) }
    createHorizontalChain(c, d)
    constrain(c) {
        end.linkTo(d.start, 8.dp)
        Unit
    }
}

fun ConstraintSetScope.loops(refs: List<ConstrainedLayoutReference>, d: ConstrainedLayoutReference) {
    for (c in refs) {
        createHorizontalChain(c, d)
        constrain(c) {
            end.linkTo(d.start, 8.dp)
            Unit
        }
    }
    refs.forEach {
        createHorizontalChain(it, d)
        constrain(it) {
            end.linkTo(d.start, 8.dp)
            Unit
        }
    }
    refs.forEach { c ->
        createHorizontalChain(c, d)
        constrain(c) {
            end.linkTo(d.start, 8.dp)
            Unit
        }
    }
    refs.zipWithNext { c, e ->
        createHorizontalChain(c, e)
        constrain(c) {
            end.linkTo(e.start, 8.dp)
            Unit
        }
        Unit
    }
}
