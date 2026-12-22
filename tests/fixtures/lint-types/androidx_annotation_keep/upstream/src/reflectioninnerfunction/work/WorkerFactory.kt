package reflectioninnerfunction.work
import android.content.Context
import reflectioninnerfunction.work.WorkerParameters
import reflectioninnerfunction.work.ListenableWorker
abstract class WorkerFactory {
  abstract fun createWorker(context: Context, name: String, parameters: WorkerParameters): ListenableWorker?
}
