package androidx.work
class WorkManager {
    fun enqueue(request: WorkRequest) {}
}
open class WorkRequest
class PeriodicWorkRequest : WorkRequest()
class OneTimeWorkRequest : WorkRequest()
