package com.ex

import android.util.Log

class A : android.app.Activity() {
    fun f() {
        Log.d("T", "x" + hashCode())
    }
}
