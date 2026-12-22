package field1.keeptest

import field1.api.Foo

fun fieldStatic(): Foo? {
    val foo = runCatching {
        val classLoader = Foo::class.java.classLoader!!
        val className = "com.example.SomeClass"
        val fieldName = "foo"
        val fieldRef = classLoader.loadClass(className).getField(fieldName)
        fieldRef.get(null) as? Foo
    }
    return foo.getOrNull()
}
