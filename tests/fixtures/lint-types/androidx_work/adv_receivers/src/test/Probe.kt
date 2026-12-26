package test

import androidx.work.Constraints.Builder as Real
class Other {
    fun setRequiresDeviceIdle(enabled: Boolean) = this
    fun setRequiresCharging(enabled: Boolean) = this
}
fun constraints() {
    Real().setRequiresDeviceIdle(true).setRequiresCharging(true).build()
    Real().setRequiresDeviceIdle(false).setRequiresCharging(true).build()
    Other().setRequiresDeviceIdle(true).setRequiresCharging(true)
}
