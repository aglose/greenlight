package crash

class Foo
class Thiz { private var clazz: Class<*>? = null; fun set(clazz: Class<Foo>) { this.clazz = clazz; clazz.getMethod("set") } }

fun after() { Class.forName("a.b.After") }
