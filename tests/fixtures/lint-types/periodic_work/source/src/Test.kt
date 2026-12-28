package test.example
import androidx.work.*
fun test(manager: WorkManager, request: PeriodicWorkRequest, once: OneTimeWorkRequest) {
    manager.enqueue(request)
    manager.enqueue(once)
}
