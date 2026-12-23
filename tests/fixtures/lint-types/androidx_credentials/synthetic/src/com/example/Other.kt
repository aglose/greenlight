package com.example

suspend fun getter(s: Synthetic) { s.m.getCredential(s.getter, s.r) }
suspend fun body(s: Synthetic) { s.m.getCredential(s.body, s.r) }
suspend fun target(s: Synthetic) { s.m.getCredential(s.target, s.r) }
suspend fun plain(s: Synthetic) { s.m.getCredential(s.plain, s.r) }
