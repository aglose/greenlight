// What a `do` declares is seen in its condition, and a callee that is no name.
package taken.scopes

import androidx.annotation.GuardedBy

class Scopes {
    @GuardedBy("this") private var a = 1
    @GuardedBy("this") private fun g() = 1
    private var other = Any()

    fun inCondition() { do { val a = 1; a } while (a > 0); a }
    fun notInCondition() { do { run { val a = 1; a } } while (a > 0) }
    fun after() { do { val b = 1 } while (b > 0); while (a > 1) { val a = 1; a } }

    fun calledLambda() { synchronized(other) { }; { a }() }
    fun calledFunction() { synchronized(other) { }; (fun() { a })() }
    fun calledReference() { synchronized(other) { }; (::g)() }
    fun calledResult() { synchronized(other) { }; make(a)(1) }
    fun calledElement(l: List<(Int) -> Int>) { synchronized(other) { }; l[a](1) }
    fun calledWith(l: (Int) -> Int) { synchronized(other) { }; l(a) }
    private fun make(i: Int): (Int) -> Int = { i }
}
