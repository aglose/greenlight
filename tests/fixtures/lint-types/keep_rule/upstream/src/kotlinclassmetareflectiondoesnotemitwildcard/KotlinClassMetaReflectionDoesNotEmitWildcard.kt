package kotlinclassmetareflectiondoesnotemitwildcard

class WildcardMetaReflectionTest {
    fun testMetaReflection() {
        val getDeclaredMethod =
            Class::class
                .java
                .getDeclaredMethod(
                    "getDeclaredMethod",
                    String::class.java,
                    arrayOf<Class<*>>()::class.java,
                )
    }
}
