package own.lifecycle

import android.app.Activity
import android.app.Application
import android.app.Service
import android.content.Intent
import android.os.IBinder
import androidx.activity.ComponentActivity
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ViewModel
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

private val ticks = MutableStateFlow("")

// 1. Cancelled in onDestroy.
class CancelsService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onCreate() { super.onCreate(); scope.launch { ticks.collect { } } }
    override fun onDestroy() { scope.cancel(); super.onDestroy() }
}

// 2. Children cancelled through the context.
class CancelsChildren : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
    override fun onStop() { scope.coroutineContext.cancelChildren(); super.onStop() }
}

// 3. var, recreated per session.
class VarScope : Activity() {
    private var scope: CoroutineScope? = null
    override fun onStart() { super.onStart(); scope = MainScope().also { s -> s.launch { ticks.collect { } } } }
    override fun onStop() { scope?.cancel(); super.onStop() }
}

// 4. Object: process lifetime.
object Poster {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    fun start() { scope.launch { ticks.collect { } } }
}

// 5. Plain class: not a lifecycle component.
class Surface {
    private val scope = MainScope()
    fun follow() { scope.launch { ticks.collect { } } }
}

// 6. Application: process lifetime.
class App : Application() {
    private val scope = MainScope()
    override fun onCreate() { super.onCreate(); scope.launch { ticks.collect { } } }
}

// 7. Parented context.
class Parented : ComponentActivity() {
    private val scope = CoroutineScope(lifecycleScope.coroutineContext + Dispatchers.Default)
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
}

// 8. Job with a parent.
class ChildJob(parent: Job) : ViewModel() {
    private val scope = CoroutineScope(Job(parent) + Dispatchers.Main)
    init { scope.launch { ticks.collect { } } }
}

// 9. Finite work only.
class Finite : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { refresh() } }
    private suspend fun refresh() {}
}

// 10. Handed to ViewModel, which closes it.
class HandedOff(private val scope: CoroutineScope = MainScope()) : ViewModel(scope) {
    init { scope.launch { ticks.collect { } } }
}

// 11. Passed to a closer.
class ScopeCloser(private val s: CoroutineScope) : DefaultLifecycleObserver {
    override fun onDestroy(owner: LifecycleOwner) = s.cancel()
}
class ClosedViaObserver : ComponentActivity() {
    private val scope = MainScope()
    init { lifecycle.addObserver(ScopeCloser(scope)) }
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
}

// 12. Injected dispatcher.
class Injected(dispatcher: CoroutineDispatcher) : ViewModel() {
    private val scope = CoroutineScope(dispatcher)
    init { scope.launch { ticks.collect { } } }
}

// 13. Lifecycle-owned scopes.
class Owned : ComponentActivity() {
    override fun onStart() { super.onStart(); lifecycleScope.launch { ticks.collect { } } }
}
class OwnedVm : ViewModel() {
    init { viewModelScope.launch { ticks.collect { } } }
}

// 14. Delegated property.
class LazyScope : ComponentActivity() {
    private val scope by lazy { MainScope() }
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
}

// 15. Cancelled from a nested class (private member visible).
class Outer : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
    inner class Stopper { fun stop() = scope.cancel() }
}

// 16. The collector runs in a coroutine launched inside: the scope's own block ends.
class Nested : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { lifecycleScope.launch { ticks.collect { } } } }
}

// 17. Not private: another file may cancel it.
class Visible : ComponentActivity() {
    val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
}

// 18. `Job()` is not resolved (an interface and a function share the name): unknown, silent.
class UnknownJob : ComponentActivity() {
    private val scope = CoroutineScope(Job() + Dispatchers.Main)
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
}
