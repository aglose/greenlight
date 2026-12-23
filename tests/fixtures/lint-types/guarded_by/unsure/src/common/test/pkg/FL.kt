package test.pkg.fl

import androidx.annotation.GuardedBy

internal expect class FileLock(filename: String) { fun lock() }
expect class Two() { fun lock() }
expect class Three() { fun lock() }
expect fun top()
expect val prop: Int
