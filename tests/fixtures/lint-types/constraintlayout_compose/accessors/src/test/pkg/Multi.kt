@file:JvmMultifileClass
@file:JvmName("Facade")

package test.pkg.multi

import androidx.constraintlayout.compose.ConstraintSetScope

val scope: ConstraintSetScope get() = TODO()
val prop = run { val (a, b) = scope.createRefsFor("a"); 1 }
val lazily by lazy { val (a, b) = scope.createRefsFor("a"); 1 }
val getter: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
var both: Any
    get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    set(value) { val (a, b) = scope.createRefsFor("a") }
fun function() { val (a, b) = scope.createRefsFor("a") }
class C { init { val (a, b) = scope.createRefsFor("a") } }
