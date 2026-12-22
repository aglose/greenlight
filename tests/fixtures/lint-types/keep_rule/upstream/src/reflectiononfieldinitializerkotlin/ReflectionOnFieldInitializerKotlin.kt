package reflectiononfieldinitializerkotlin
// From compose/runtime/runtime/src/nonEmulatorJvmTest/kotlin/androidx/compose/runtime/reflect/ComposableMethodTest.kt
class ComposableMethodTest {
    private val clazz = Class.forName("androidx.compose.runtime.reflect.ComposableMethodTestKt")
    private val wrapperClazz = Class.forName("androidx.compose.runtime.reflect.ComposablesWrapper")
    private val composable = clazz.declaredMethods.find { it.name == "composableFunction" }!!
    private val composableMethod =
        wrapperClazz.declaredMethods.find { it.name == "composableMethod" }!!
}
