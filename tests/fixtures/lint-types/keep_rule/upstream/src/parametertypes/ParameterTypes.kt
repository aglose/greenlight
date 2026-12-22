package parametertypes

import androidx.annotation.keep.UsesReflectionToAccessMethod

class KotlinTest {
    // Printer.print(Integer first, int second, List<String>, String[], String[][])
    @Throws(Exception::class)
    fun simpleCall(p: Any?, s: String?) {
        Class.forName("androidx.api.Printer")
            .getDeclaredMethod(
                "print",
                Integer::class.java,
                Integer.TYPE,
                MutableList::class.java,
                Array<String>::class.java,
                Array<Array<String>>::class.java,
            )
            .invoke(p, s) // ERROR 2
    }

    @UsesReflectionToAccessMethod(
        className = "androidx.api.Printer",
        methodName = "print",
        parameterTypes = [Integer::class, Int::class, List::class, Array<String>::class, Array<Array<String>>::class]
    )
    @Throws(Exception::class)
    fun alreadyAnnotated(p: Any?, s: String?) {
        Class.forName("androidx.api.Printer")
            .getDeclaredMethod(
                "print",
                Integer::class.java,
                Integer.TYPE,
                List::class.java,
                Array<String>::class.java,
                Array<Array<String>>::class.java,
            )
            .invoke(p, s) // OK 3
    }
}
