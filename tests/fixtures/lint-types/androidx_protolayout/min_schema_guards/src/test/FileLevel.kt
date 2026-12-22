@file:RequiresApi(33)

package test

import androidx.annotation.RequiresApi

val fileTop = s200()

fun fileLevel() {
    s200()
    s300()
}

class FileLevel {
    @RequiresApi(30)
    fun f() = s200()
}
