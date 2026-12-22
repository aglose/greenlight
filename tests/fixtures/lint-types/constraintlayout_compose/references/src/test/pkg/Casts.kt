package test.pkg.casts

import androidx.constraintlayout.compose.ConstraintSetScope
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

// A `this` that is smart cast to a class with its own `createRefsFor`.
class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

interface Mine {
    fun createRefsFor(vararg ids: Any): Refs = Refs(ids.toList())
}

@OptIn(ExperimentalContracts::class)
fun isMine(any: Any): Boolean {
    contract { returns(true) implies (any is Mine) }
    return any is Mine
}

@OptIn(ExperimentalContracts::class)
fun Any.isMineToo(): Boolean {
    contract { returns(true) implies (this@isMineToo is Mine) }
    return this is Mine
}

fun ConstraintSetScope.isExpression(any: Any) {
    any.apply {
        if (this is Mine) {
            val (a, b) = createRefsFor("a")
        }
        val (c, d) = createRefsFor("a")
    }
}

fun ConstraintSetScope.whenSubject(any: Any) {
    any.apply {
        when (this) {
            is Mine -> {
                val (a, b) = createRefsFor("a")
            }
            else -> {
                val (a, b) = createRefsFor("a")
            }
        }
    }
}

fun ConstraintSetScope.cast(any: Any) {
    with(any) {
        this as Mine
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.checked(any: Any) {
    with(any) {
        check(this is Mine)
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.contracts(any: Any) {
    any.apply {
        if (isMine(this)) {
            val (a, b) = createRefsFor("a")
        }
    }
    any.apply {
        if (isMineToo()) {
            val (a, b) = createRefsFor("a")
        }
    }
}

fun ConstraintSetScope.other(any: Any) {
    any.apply {
        if (any is Mine) {
            val (a, b) = createRefsFor("a")
        }
    }
    with(any as Mine) {
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.plain(any: Any) {
    any.apply {
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.alias(any: Any) {
    any.apply {
        val self = this
        if (self is Mine) {
            val (a, b) = createRefsFor("a")
        }
    }
    any.apply {
        val self = this
        when (self) {
            is Mine -> {
                val (a, b) = createRefsFor("a")
            }
        }
    }
    any.apply {
        val self = this
        self as Mine
        val (a, b) = createRefsFor("a")
    }
    any.apply {
        val self = this
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.lambdas(any: Any) {
    any.apply {
        let { self ->
            if (self is Mine) {
                val (a, b) = createRefsFor("a")
            }
        }
        also {
            if (it is Mine) {
                val (a, b) = createRefsFor("a")
            }
        }
        val mine = this is Mine
        if (mine) {
            val (a, b) = createRefsFor("a")
        }
        if (this == any && any is Mine) {
            val (a, b) = createRefsFor("a")
        }
    }
}

fun ConstraintSetScope.equality(any: Any, mine: Mine) {
    any.apply {
        if (this === mine) {
            val (a, b) = createRefsFor("a")
        }
    }
    any.apply {
        if (this == mine) {
            val (a, b) = createRefsFor("a")
        }
    }
    any.apply {
        val self = this
        val again = (self)
        if (mine === again) {
            val (a, b) = createRefsFor("a")
        }
    }
}

fun ConstraintSetScope.subject(any: Any) {
    any.apply {
        when (val self = this) {
            is Mine -> {
                val (a, b) = createRefsFor("a")
            }
        }
    }
}

fun ConstraintSetScope.safe(any: Any) {
    any.apply {
        val self = this as? Mine
        if (self != null) {
            val (a, b) = createRefsFor("a")
        }
    }
    any.apply {
        this as? Mine ?: return
        val (a, b) = createRefsFor("a")
    }
}
