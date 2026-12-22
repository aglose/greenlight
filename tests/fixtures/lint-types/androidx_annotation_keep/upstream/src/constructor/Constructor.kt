package constructor

fun callConstructor(): Any? {
    return try {
        val impl = Class.forName("androidx.transition.FragmentTransitionSupport")
        impl.getDeclaredConstructor().newInstance()
    } catch (ignored: Exception) {
        null
    }
}
