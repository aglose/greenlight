package test.example

import androidx.work.*

@Suppress("BadPeriodicWorkRequestEnqueue")
fun schedule(manager: WorkManager, request: PeriodicWorkRequest, periodic: List<PeriodicWorkRequest>, work: List<WorkRequest>) {
    manager.enqueue(request)
    manager.enqueue(periodic)
    manager.enqueue(work)
    manager.enqueue(listOf(request))
}

class Other {
    fun enqueue(request: PeriodicWorkRequest) {}
}

fun ok(manager: WorkManager, request: WorkRequest, once: OneTimeWorkRequest, periodic: PeriodicWorkRequest) {
    manager.enqueue(request)
    manager.enqueue(once)
    manager.enqueue(listOf(once))
    manager.enqueue(mutableListOf(periodic))
    Other().enqueue(periodic)
}
