package named

fun before() { Class.forName("a.Before") }
// No type to lint, which fails on the file.
fun c01() { Class.forName("a.int").getMethod("c01") }
fun after() { Class.forName("a.After") }
