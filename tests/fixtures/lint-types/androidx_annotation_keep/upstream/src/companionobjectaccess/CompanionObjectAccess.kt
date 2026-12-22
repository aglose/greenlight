package companionobjectaccess

import android.content.Context

// From compose/ui/ui-inspection/src/main/java/androidx/compose/ui/inspection/ComposeLayoutInspector.kt
private fun hotReload2(context: Context) {
    val hotReload = Class.forName("androidx.compose.runtime.HotReloader")
    val companion = hotReload.getField("Companion").get(null)
    val save = companion.javaClass.getDeclaredMethod("saveStateAndDispose", Any::class.java)
    val load = companion.javaClass.getDeclaredMethod("loadStateAndCompose", Any::class.java)
    save.isAccessible = true
    load.isAccessible = true
    // Add a context parameter even though it is not currently used.
    // (It was required in earlier versions of the Compose runtime.)
    val state = save(companion, context)
    load(companion, state)
}
