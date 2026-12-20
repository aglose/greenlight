package own.lifecycle

import android.app.Dialog
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import android.view.View
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.fragment.app.Fragment
import androidx.lifecycle.ViewModel
import kotlinx.coroutines.CoroutineName
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch

object Ticker { lateinit var ticks: StateFlow<String> }

class ClockActivity : ComponentActivity() {
    private val scope = MainScope()
    lateinit var label: TextView
    override fun onStart() {
        super.onStart()
        scope.launch { Ticker.ticks.collect { label.text = it } }
    }
}

class ClockFragment : Fragment() {
    private val uiScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    override fun onResume() {
        super.onResume()
        Ticker.ticks.onEach { requireView().contentDescription = it }.launchIn(uiScope)
    }
}

class PollingService : Service() {
    private val work = CoroutineScope(SupervisorJob() + Dispatchers.IO + CoroutineName("poll"))
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onCreate() {
        super.onCreate()
        work.launch { while (true) { delay(60_000); poll() } }
    }
    private fun poll() {}
}

class ClockView(context: Context) : View(context) {
    private val viewScope = MainScope()
    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        viewScope.launch { Ticker.ticks.collectLatest { contentDescription = it } }
    }
}

class SearchViewModel : ViewModel() {
    private val bg = CoroutineScope(Dispatchers.Default)
    init { bg.launch { awaitCancellation() } }
}

class ClockDialog(context: Context) : Dialog(context) {
    private val dialogScope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    override fun onStart() {
        super.onStart()
        dialogScope.launch { Ticker.ticks.collect { setTitle(it) } }
    }
}

// `this.scope`, and a finite use beside the endless one.
class TwoUses : ComponentActivity() {
    private val scope = MainScope()
    override fun onStart() {
        super.onStart()
        this.scope.launch { Ticker.ticks.collect { } }
        scope.launch { delay(1) }
    }
}
