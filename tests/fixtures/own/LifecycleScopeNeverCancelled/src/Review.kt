package own.lifecycle.review

import androidx.activity.ComponentActivity
import androidx.lifecycle.ViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.launch

private val ticks = MutableStateFlow("")

// Silent: the only coroutine's Job is kept and cancelled (38).
class KeptJob : ViewModel() {
    private val scope = MainScope()
    private val task = scope.launch { awaitCancellation() }
    override fun onCleared() { task.cancel() }
}

// Silent: the same with launchIn.
class KeptLaunchIn : ComponentActivity() {
    private val scope = MainScope()
    private var job: Job? = null
    override fun onStart() { super.onStart(); job = ticks.launchIn(scope) }
    override fun onStop() { job?.cancel(); super.onStop() }
}

// Silent: cancelled under backticks.
class Backticked : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { ticks.collect { } } }
    override fun onDestroy() { `scope`.cancel(); super.onDestroy() }
}

// Silent: the loop ends.
class LoopEnds : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { while (true) { delay(10); if (isFinishing) break } } }
}

// Silent: the Job is the value of a lambda that may keep it.
class LambdaValue : ComponentActivity() {
    private val scope = MainScope()
    val starter: () -> Job = { scope.launch { awaitCancellation() } }
}

// Reported: the Job is thrown away.
class Thrown : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() { super.onStart(); scope.launch { awaitCancellation() } }
}
