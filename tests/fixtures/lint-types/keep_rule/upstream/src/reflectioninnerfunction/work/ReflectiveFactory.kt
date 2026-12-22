package reflectioninnerfunction.work
import android.content.Context
import reflectioninnerfunction.work.WorkerParameters
import reflectioninnerfunction.work.ListenableWorker
import reflectioninnerfunction.work.WorkerFactory
import java.lang.reflect.Constructor

class ReflectiveFactory: WorkerFactory() {
  override fun createWorker(context: Context, name: String, parameters: WorkerParameters): ListenableWorker? {
    fun createWorkerBlock(): ListenableWorker {
      val klass = Class.forName(name).asSubclass(ListenableWorker::class.java)
      val constructor = klass.getDeclaredConstructor(Context::class.java, WorkerParameters::class.java)
      val instance = constructor.newInstance(context, parameters)
      return instance
    }

    return createWorkerBlock()
  }
}
