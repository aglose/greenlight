package reflectionannotatedinnerfunction.work
import android.content.Context
import reflectionannotatedinnerfunction.work.WorkerParameters
import reflectionannotatedinnerfunction.work.ListenableWorker
abstract class WorkerFactory {
  abstract fun createWorker(context: Context, name: String, parameters: WorkerParameters): ListenableWorker?
}
