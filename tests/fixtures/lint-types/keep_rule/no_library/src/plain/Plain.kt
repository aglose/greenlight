package plain

class Plain {
    fun load() = Class.forName("a.b.Plugin").getDeclaredConstructor().newInstance()
    fun name() { Class.forName("a.b.Name") }
    fun method() { String::class.java.getMethod("trim").invoke("") }
}
