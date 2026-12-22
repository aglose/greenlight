package documentationexample
fun simpleCall(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s)
}
