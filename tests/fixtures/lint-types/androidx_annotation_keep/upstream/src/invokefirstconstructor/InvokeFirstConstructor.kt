package invokefirstconstructor

fun callMethodByFilter(instance: Any) {
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val instanceA = wrapper.constructors.first().newInstance()
}
