package kotlininvokesyntax

// From compose/ui/ui-inspection/src/main/java/androidx/compose/ui/inspection/ComposeLayoutInspector.kt
fun invokeSyntax(instance: Any) {
    // This is needed to get composables from dialogs etc.
    val wrapper = Class.forName("androidx.compose.ui.platform.WrappedComposition")
    val field = wrapper.getDeclaredMethod("getOwner")
    field(instance)
}
