package test.pkg

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

class Holder(var job: Job?)

fun stop(job: Job, holder: Holder, scope: CoroutineScope) {
  job.cancel()
  job.cancel(null)
  job.cancel("message")
  holder.job?.cancel()
  if (job.isActive) {
    scope.cancel()
  }
  scope.launch {
    job.cancel()
  }.cancel()
  scope.coroutineContext.cancel()
  val child: Job = scope.launch { }
  child.cancel()
}
