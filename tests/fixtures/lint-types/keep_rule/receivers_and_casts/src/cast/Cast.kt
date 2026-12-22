package cast

import androidx.annotation.keep.UsesReflectionToAccessField
import androidx.annotation.keep.UsesReflectionToAccessMethod
import common.*

// The library's version takes a member named `<init>` for a constructor, and its class from the cast.
class Cast {
    fun c01(o: Any) { val z = o.javaClass.getMethod("<init>").invoke(o) as Foo }
    fun c02(o: Any) { val z = o.javaClass.getMethod("c02").invoke(o) as Foo }
    fun c03(o: Any) { val z = Class.forName(o.toString()).getConstructor().newInstance() as Foo }

    // `Int::class` is the type of an `Integer` too.
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "m", fieldType = Int::class)
    fun c04(o: Any) { val z = Foo::class.java.getDeclaredField("m").get(o) as Integer }

    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "m", fieldType = String::class)
    fun c05(o: Any) { val z = Foo::class.java.getDeclaredField("m").get(o) as Integer }

    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "m", returnType = Int::class)
    fun c06(o: Any) { val z = Foo::class.java.getDeclaredMethod("m").invoke(o) as Int }
}
