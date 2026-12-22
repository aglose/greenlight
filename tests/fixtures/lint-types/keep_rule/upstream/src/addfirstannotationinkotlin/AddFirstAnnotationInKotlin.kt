package addfirstannotationinkotlin

fun simpleCall(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // ERROR 1
}

fun simpleCallWithLoadClass(p: Any, s: String) {
    p.javaClass.classLoader?.loadClass("androidx.api.Printer")
        ?.getDeclaredMethod("print", String::class.java)
        ?.invoke(p, s) // ERROR 2
}
