package com.example

import androidx.annotation.NonNull
import androidx.annotation.Nullable

class Redundant(@Nullable val p1: String?, @NonNull val p2: Int) {
    @Nullable val a: String? = null
    @NonNull val b: String = ""
    @javax.annotation.Nullable val j1: String? = null
    @javax.annotation.Nonnull val j2: String = ""
    @javax.annotation.Nonnull val j3: String? = null

    @Nullable fun f(@Nullable x: String?): String? = x
    @NonNull fun g(@NonNull y: String): String = y
    @NonNull fun mixed(@Nullable x: String?): String = x ?: ""
}
