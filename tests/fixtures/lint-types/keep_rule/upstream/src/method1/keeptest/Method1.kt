package method1.keeptest

import method1.api.Foo

fun callStatic(): Foo? {
    val foo = runCatching {
        val classLoader =
            Foo::class.java.classLoader!! // this is an arbitrary way to get a classloader
        val className = "com.example.SomeClass"
        val methodName = "getFoo"
        val methodRef = classLoader.loadClass(className).getMethod(methodName)
        methodRef.invoke(null) as? Foo
    }
    return foo.getOrNull()
}
