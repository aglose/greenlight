package generictypeparameterupperbound

open class ViewModel

class GenericFactory {
    fun <T : ViewModel> create(modelClass: Class<T>): T {
        return modelClass.getDeclaredConstructor().newInstance()
    }

    fun <T : ViewModel> createViaHandle(modelClass: Class<T>): T {
        val constructor = modelClass.getDeclaredConstructor()
        return constructor.newInstance()
    }
}
