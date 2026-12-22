package method2.keeptest

import method2.api.Bar
import method2.api.Foo

fun callStaticMulti(): Foo? {
    val foo = runCatching {
        val classLoader =
            Foo::class.java.classLoader!! // this is an arbitrary way to get a classloader
        val className = "com.example.SomeClass"
        val methodName = "getFoo"
        val clazz = classLoader.loadClass(className)
        if (clazz.getMethod("getBar").invoke(null) as? Bar == null) {
            return null
        }

        clazz.getMethod(methodName).invoke(null) as? Foo
    }
    return foo.getOrNull()
}
