// Issue 174: in a script, a declaration after an expression body's `;` is no error.
fun x() = 1; x()
fun y() = 2; val z = 3
