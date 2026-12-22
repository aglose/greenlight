package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun s200() = 3

@RequiresSchemaVersion(major = 1, minor = 300)
fun s300() = 3

@RequiresSchemaVersion(major = 1, minor = 400)
fun s400() = 3

@RequiresSchemaVersion(major = 1, minor = 500)
fun s500() = 3

@RequiresSchemaVersion(major = 1, minor = 600)
fun s600() = 3

@RequiresSchemaVersion(major = 1, minor = 700)
fun s700() = 3

@RequiresSchemaVersion(major = 2, minor = 0)
fun major2() = 3

@RequiresSchemaVersion(major = 2, minor = 200)
fun major2Minor200() = 3

fun all() {
    s200()
    s300()
    s400()
    s500()
    s600()
    s700()
    major2()
    major2Minor200()
}
