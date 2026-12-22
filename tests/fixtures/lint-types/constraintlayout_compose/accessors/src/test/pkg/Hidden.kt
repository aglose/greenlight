package test.pkg.hidden

import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.Dimension

val scope: ConstraintSetScope = TODO()

const val LEVEL = "HIDDEN"

@Deprecated("", level = DeprecationLevel.HIDDEN)
val topGetter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@Deprecated("", level = DeprecationLevel.HIDDEN)
val topInitializer = run { val (a, b) = scope.createRefsFor("a"); 1 }

@Deprecated("", level = DeprecationLevel.HIDDEN)
val topDelegate by lazy { val (a, b) = scope.createRefsFor("a"); 1 }

@Deprecated("", level = DeprecationLevel.HIDDEN)
var topBoth: Any = 1
    get() { val (a, b) = scope.createRefsFor("a"); return field }
    set(value) { val (a, b) = scope.createRefsFor("a"); field = value }

@Deprecated("", ReplaceWith("x"), DeprecationLevel.HIDDEN)
val String.positional: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@Deprecated("HIDDEN", level = DeprecationLevel.ERROR)
val error: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@Deprecated("HIDDEN")
val warning: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@get:Deprecated("", level = DeprecationLevel.HIDDEN)
val siteGetter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

val accessorItself: Any
    @Deprecated("", level = DeprecationLevel.HIDDEN)
    get() { val (a, b) = scope.createRefsFor("a"); return 1 }

var setterOnly: Any
    get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    @Deprecated("", level = DeprecationLevel.HIDDEN)
    set(value) { val (a, b) = scope.createRefsFor("a") }

@get:JvmSynthetic
val synthetic: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@Deprecated("", level = DeprecationLevel.HIDDEN)
class HiddenClass {
    val x: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    fun f() { val (a, b) = scope.createRefsFor("a") }
    init { val (a, b) = scope.createRefsFor("a") }
}

class Members {
    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val getter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val nested: Any get() {
        val o = object { fun f() { val (a, b) = scope.createRefsFor("a") } }
        fun g() { val (a, b) = scope.createRefsFor("a") }
        return o
    }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val initializer = run { val (a, b) = scope.createRefsFor("a"); 1 }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val delegate by lazy { val (a, b) = scope.createRefsFor("a"); 1 }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    private val private: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    fun function(d: Any = run { val (a, b) = scope.createRefsFor("a"); 1 }) { val (a, b) = scope.createRefsFor("a") }

    @Deprecated("", level = DeprecationLevel.HIDDEN)
    constructor() { val (a, b) = scope.createRefsFor("a") }

    companion object {
        @Deprecated("", level = DeprecationLevel.HIDDEN)
        val inCompanion: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    }
}

interface Hidden {
    @Deprecated("", level = DeprecationLevel.HIDDEN)
    val getter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
}

class Primary @Deprecated("", level = DeprecationLevel.HIDDEN) constructor(
    @Deprecated("", level = DeprecationLevel.HIDDEN) val p: Any = run { val (a, b) = scope.createRefsFor("a"); 1 },
)

@Deprecated("", level = DeprecationLevel.HIDDEN)
var ConstrainScope.size: Dimension
    get() { return width }
    set(value) {
        width = Dimension.matchParent
        centerTo(TODO() as ConstrainedLayoutReference)
        Unit
    }

@SinceKotlin("99.0") val since: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
@PublishedApi internal val published: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }

@JvmInline
value class Value(val any: Any) : Hidden {
    override val getter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    val own: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    val String.extension: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    fun function() { val (a, b) = scope.createRefsFor("a") }
    init { val (a, b) = scope.createRefsFor("a") }
}

@set:JvmSynthetic
var setterOnlySynthetic: Any
    get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    set(value) { val (a, b) = scope.createRefsFor("a") }
