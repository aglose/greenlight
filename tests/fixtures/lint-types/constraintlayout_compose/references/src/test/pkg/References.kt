package test.pkg

import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.MotionScene
import androidx.constraintlayout.compose.MotionSceneScope

const val TITLE = "title"

typealias Id = String

enum class Ids { TITLE, BODY }

class Holder(val id: String, val any: Any)

fun idOf(n: Int): String = "id$n"

val sets = ConstraintSet {
    val (none) = createRefsFor()
    val (one) = createRefsFor("one")
    val (first, second) = createRefsFor("one")
    val (a, _) = createRefsFor("a")
    val (b, _, _) = createRefsFor("b", "c")
    val (c) = createRefsFor("b", "c", "d")
    val (d, e) = this.createRefsFor("a")
    val (f, g) = this@ConstraintSet.createRefsFor("a")
}

fun ConstraintSetScope.kinds(id: String, other: Id, any: Any, number: Int, holder: Holder, maybe: String?) {
    val (constant1, constant2) = createRefsFor(TITLE)
    val (parameter1, parameter2) = createRefsFor(id)
    val (alias1, alias2) = createRefsFor(other)
    val (any1, any2) = createRefsFor(any)
    val (number1, number2) = createRefsFor(number)
    val (literal1, literal2) = createRefsFor(1)
    val (mixed1, mixed2) = createRefsFor("a", "b", 3)
    val (enum1, enum2) = createRefsFor(Ids.TITLE)
    val (name1, name2) = createRefsFor(Ids.TITLE.name)
    val (template1, template2) = createRefsFor("a$number")
    val (sum1, sum2) = createRefsFor("a" + number)
    val (sum3, sum4) = createRefsFor(id + "x")
    val (call1, call2) = createRefsFor(idOf(1))
    val (member1, member2) = createRefsFor(holder.id)
    val (member3, member4) = createRefsFor(holder.any)
    val (string1, string2) = createRefsFor(number.toString())
    val (paren1, paren2) = createRefsFor(("a"))
    val (elvis1, elvis2) = createRefsFor(maybe ?: "x")
    val (bang1, bang2) = createRefsFor(maybe!!)
    val (if1, if2) = createRefsFor(if (number > 1) "a" else "b")
    val (when1, when2) = createRefsFor(when (number) { 1 -> "a" else -> "b" })
    val (cast1, cast2) = createRefsFor(any as String)
    val (cast3, cast4) = createRefsFor(any)
    val (raw1, raw2) = createRefsFor("""raw""")
    val (raw3, raw4) = createRefsFor("""raw $id""")
    val (trim1, trim2) = createRefsFor("""raw""".trimIndent())
    val (lambda1, lambda2) = createRefsFor({ "a" })
    val (object1, object2) = createRefsFor(object {})
    val (char1, char2) = createRefsFor('a')
    val (null1, null2) = createRefsFor(id, *arrayOf("b", "c"))
    val (spread1, spread2, spread3) = createRefsFor(*arrayOf("b", "c"))
    val (named1, named2, named3) = createRefsFor(ids = arrayOf("b", "c"))
    val (builder1, builder2) = createRefsFor(buildString { append("a") })
    val (concat1, concat2) = createRefsFor("a" + "b" + "c")
    val (kclass1, kclass2) = createRefsFor(String::class)
    val (java1, java2) = createRefsFor(System.getProperty("a"))
    val (java3, java4) = createRefsFor(java.util.Locale.ROOT.toString())
    val (labeled1, labeled2) = createRefsFor(id.let { it })
    val (labeled3, labeled4) = createRefsFor(id.run { this })
    val (labeled5, labeled6) = createRefsFor(id.apply { })
}

fun ConstraintSetScope.casts(any: Any, text: CharSequence) {
    if (any is String) {
        val (a, b) = createRefsFor(any)
    }
    if (text is String) {
        val (a, b) = createRefsFor(text)
    }
    any as String
    val (c, d) = createRefsFor(any)
}

fun <T : String> ConstraintSetScope.bounded(t: T) {
    val (a, b) = createRefsFor(t)
}

fun <T> ConstraintSetScope.generic(t: T, list: List<String>, map: Map<String, String>) where T : Any {
    val (a, b) = createRefsFor(t)
    val (c, d) = createRefsFor(list[0])
    val (e, f) = createRefsFor(list.first())
    val (g, h) = createRefsFor(map.getValue("a"))
    val (i, j) = createRefsFor(list)
    for (id in list) {
        val (k, l) = createRefsFor(id)
    }
    list.forEach {
        val (m, n) = createRefsFor(it)
    }
    list.forEach { id ->
        val (o, p) = createRefsFor(id)
    }
    var x = "a"
    val (q, r) = createRefsFor(x)
    val y: Any = "a"
    val (s, u) = createRefsFor(y)
    val z = "a"
    val (v, w) = createRefsFor(z)
}

fun outside(scope: ConstraintSetScope, motion: MotionSceneScope, maybe: ConstraintSetScope?) {
    val (a, b) = scope.createRefsFor("a")
    val (c, d) = motion.createRefsFor("a")
    val refs = scope.createRefsFor("a")
    val (e, f) = refs
    val (g, h) = with(scope) { createRefsFor("a") }
    val (i, j) = scope.run { createRefsFor("a") }
    val (k, l) = maybe!!.createRefsFor("a")
    val (m, n) = maybe?.createRefsFor("a") ?: return
    val (o, p) = (scope.createRefsFor("a"))
    val (q, r) = if (maybe != null) scope.createRefsFor("a") else scope.createRefsFor("a", "b")
    val (s, t) = scope
        .createRefsFor("a")
    val (u, v) = scope.createRefsFor(
        "a",
    )
    val (w, x) = run {
        val inner = scope.createRefsFor("a")
        val (y, z) = scope.createRefsFor("a", "b", "c")
        inner
    }
    scope.apply {
        val (a1, a2) = createRefsFor("a")
    }
    val (b1, b2) = listOf(1, 2)
    val (c1, c2) = scope.createRefsFor("a").also { scope.createRefsFor("b") }
}

fun nested(scope: ConstraintSetScope) {
    val (a, b) = object {
        val refs = scope.createRefsFor("a")
        operator fun component1() = refs.component1()
        operator fun component2() = scope.createRefsFor("a", "b", "c").component2()
    }
    val (c: ConstrainedLayoutReference, d: ConstrainedLayoutReference) = scope.createRefsFor("a")
    var (e, f) = scope.createRefsFor("a")
    for ((g, h) in listOf(scope.createRefsFor("a"))) {
        scope.createRefsFor("b", "c", "d")
    }
    listOf(scope.createRefsFor("a")).forEach { (i, j) ->
        scope.createRefsFor("b", "c", "d")
    }
    val lambda: (ConstraintSetScope.ConstrainedLayoutReferences) -> Unit = { (i, j) -> scope.createRefsFor("b") }
}

val scene = MotionScene {
    val (title, body) = createRefsFor("title")
    val start = constraintSet {
        val (a, b) = createRefsFor("title")
        val (c, d) = this@MotionScene.createRefsFor("title")
        constrain(title) { }
    }
}
