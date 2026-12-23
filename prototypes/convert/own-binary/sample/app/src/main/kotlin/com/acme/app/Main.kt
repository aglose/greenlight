package com.acme.app

import android.util.Log

class Main {
    private val settings by preferencesDataStore(name = "settings")

    fun start() {
        Log.d("Main", "route:home/userId")
        Thread.sleep(250)
    }

    fun load(): Result<Int> = runCatching { 42 }
}

fun preferencesDataStore(name: String): Lazy<Int> = lazy { name.length }
