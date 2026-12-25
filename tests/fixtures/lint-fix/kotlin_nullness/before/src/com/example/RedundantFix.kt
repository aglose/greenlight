package com.example

import androidx.annotation.NonNull
import androidx.annotation.Nullable

class RedundantFix(@Nullable val p1: String?, @NonNull val p2: Int) {
    @Nullable val a: String? = null
    @NonNull
    val b: String = ""
    @androidx.annotation.Nullable val c: String? = null
    @Nullable fun f(): String? = null
    @NonNull fun g(): String = ""
    @Nullable val contradiction: String = ""
}
