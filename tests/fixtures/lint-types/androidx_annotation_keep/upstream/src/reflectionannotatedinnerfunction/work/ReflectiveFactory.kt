package reflectionannotatedinnerfunction.work
import android.content.Context
import androidx.annotation.keep.UsesReflectionToConstruct
import reflectionannotatedinnerfunction.work.WorkerParameters
import reflectionannotatedinnerfunction.work.ListenableWorker
import reflectionannotatedinnerfunction.work.WorkerFactory
import java.lang.reflect.Constructor

class ReflectiveFactory: WorkerFactory() {
  @UsesReflectionToConstruct(
    classConstant = ListenableWorker::class,
    parameterTypes = [Context::class, WorkerParameters::class]
  )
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
