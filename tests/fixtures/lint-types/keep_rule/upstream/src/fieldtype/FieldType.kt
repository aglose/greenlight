package fieldtype

import java.lang.Boolean
import java.lang.reflect.Method

class KotlinFieldType {
    private val mWrappedObject: SupportMenuItem? = null
    private var mSetExclusiveCheckableMethod: Method? = null
    fun setExclusiveCheckable(checkable: Boolean) {
        try {
            if (mSetExclusiveCheckableMethod == null) {
                mSetExclusiveCheckableMethod = mWrappedObject!!.javaClass
                    .getDeclaredMethod("setExclusiveCheckable", Boolean.TYPE)
            }
            mSetExclusiveCheckableMethod!!.invoke(mWrappedObject, checkable)
        } catch (ignore: Exception) {
        }
    }
}
