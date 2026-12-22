package test.lib

import android.os.Build

object Api {
    const val S = 33
    val Q = 33
    val O get() = 33
    val min = 33
    val cur = Build.VERSION.SDK_INT
    val curv get() = Build.VERSION.SDK_INT
    fun level() = Build.VERSION.SDK_INT
    val on = "a".isEmpty()
    enum class E { A, B }
}
fun getBuildSdkInt() = Build.VERSION.SDK_INT
fun fail2(): Unit = Unit
