package test

import android.os.Build.VERSION.SDK_INT
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun s200() = 3

@RequiresSchemaVersion(major = 1, minor = 700)
fun s700() = 3

// The project's minSdk does not count, whatever the issue's explanation says.
fun plain() {
    s200()
    s700()
}

fun checks(flag: Boolean) {
    if (SDK_INT >= 33) s200()
    if (SDK_INT >= 21) { s200(); s700() }
    if (SDK_INT < 21) { s200(); s700() }
    if (SDK_INT >= 1) s700()
    if (SDK_INT == 5) s700() else s700()
    if (flag) s700()
    if (flag || SDK_INT >= 21) s700()
    if (SDK_INT != 33) s200()
    if (SDK_INT >= 33 || SDK_INT < 21) s200()
    if (SDK_INT < 33 && SDK_INT >= 34) s200()
}

@RequiresApi(5)
fun annotated() {
    s200()
    s700()
}

fun exits() {
    if (SDK_INT < 10) return
    s200()
    s700()
}

fun exitsTogether() {
    if (SDK_INT in 20..32) return
    s200()
    if (SDK_INT < 21) return
    s200()
}
