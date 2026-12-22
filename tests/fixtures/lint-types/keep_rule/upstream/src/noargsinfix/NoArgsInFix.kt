package noargsinfix

fun accessMethodWithoutInvocation(instance: Any, content: String) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val method = wrapper.declaredMethods.firstOrNull { it.name == "setContent" } ?: return  // ERROR 1
}
