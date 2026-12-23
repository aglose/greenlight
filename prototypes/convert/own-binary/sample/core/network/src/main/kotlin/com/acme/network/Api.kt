package com.acme.network

import kotlinx.coroutines.flow.MutableStateFlow

class Api {
    val state = MutableStateFlow(0)

    fun get(path: String): Result<String> = runCatching { "secret:$path" }

    fun timeout(): Int = 30_000
}
