package androidx.work
class WorkManager {
    @Suppress("BadPeriodicWorkRequestEnqueue")
    fun enqueue(request: WorkRequest) {}
}
open class WorkRequest
class PeriodicWorkRequest : WorkRequest()
class OneTimeWorkRequest : WorkRequest()
