package methodbyfilterwithinvocation

fun accessMethodWithoutInvocation(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method = wrapper.declaredMethods.firstOrNull { it.name == "setContent" } ?: return  // ERROR 1
}

// Check various other filter methods
fun accessMethodWithoutInvocation2(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method2 = wrapper.declaredMethods.find { it.name == "setContent2" } ?: return         // ERROR 2
    val method3 = wrapper.declaredMethods.findLast { it.name == "setContent3" } ?: return     // ERROR 3
    val method4 = wrapper.declaredMethods.first { it.name == "setContent4" } ?: return        // ERROR 4
    val method5 = wrapper.declaredMethods.single { it.name == "setContent5" } ?: return       // ERROR 5
    val method6 = wrapper.declaredMethods.singleOrNull { it.name == "setContent6" } ?: return // ERROR 6
}

fun callMethodByFilter(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method = wrapper.methods.firstOrNull { it.name == "setContent" } ?: return
    method.invoke(instance, content) // ERROR 7
}

fun getFieldByFilter(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method = wrapper.fields.firstOrNull { it.name == "myField" } ?: return
    method.get(instance) // ERROR 8
}

fun callConstructorByFilter(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method = wrapper.constructors.firstOrNull { it.parameters.size == 1 } ?: return
    method.newInstance(instance, content) // ERROR 9
}
