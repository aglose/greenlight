package field1alreadyannotated.keeptest

import androidx.annotation.keep.UsesReflectionToAccessField
import field1alreadyannotated.api.Foo

@UsesReflectionToAccessField(
   className = "com.example.SomeClass",
   fieldName = "*",
   fieldType = Foo::class
)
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
