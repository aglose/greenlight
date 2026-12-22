package text

class Foo
class Crlf {
    fun a01() { Class.forName("a.b.A01") }
    fun a02() {
        Class
            .forName(
                "a.b.A02"
            )
            .getMethod("a02")
            ?.invoke(
                null
            )
    }
    fun a03() { Class.forName("""a.b
.A03""") }
}
