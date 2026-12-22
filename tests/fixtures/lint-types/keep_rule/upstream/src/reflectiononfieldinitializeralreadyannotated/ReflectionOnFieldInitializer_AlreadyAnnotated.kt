package reflectiononfieldinitializeralreadyannotated

import androidx.annotation.keep.UsesReflectionToAccessMethod

class ComposableMethodTest {
    @Suppress("ReflectionWithoutKeepAnnotations")
    private val wrapperClazz = Class.forName("androidx.compose.runtime.reflect.ComposablesWrapper")
    @UsesReflectionToAccessMethod(
        className = "androidx.compose.runtime.reflect.ComposablesWrapper",
        methodName = "composableMethod",
    )
    private val composableMethod =
        wrapperClazz.declaredMethods.find { it.name == "composableMethod" }!!
}
