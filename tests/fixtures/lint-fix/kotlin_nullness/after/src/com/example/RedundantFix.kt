package com.example

import androidx.annotation.NonNull
import androidx.annotation.Nullable

class RedundantFix(val p1: String?, val p2: Int) {
    val a: String? = null
    val b: String = ""
    val c: String? = null
    fun f(): String? = null
    fun g(): String = ""
    @Nullable val contradiction: String = ""
}
