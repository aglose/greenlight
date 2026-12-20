package own.lifecycle.suppressed

import androidx.activity.ComponentActivity
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.launch

class ById : ComponentActivity() {
    @Suppress("LifecycleScopeNeverCancelled")
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { awaitCancellation() } }
}

@Suppress("greenlight:LifecycleScopeNeverCancelled")
class ByPrefixedId : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { awaitCancellation() } }
}

@Suppress("leaks")
class BySet : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { awaitCancellation() } }
}

@Suppress("CallbackFlowWithoutAwaitClose")
class NotSuppressed : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { awaitCancellation() } }
}
