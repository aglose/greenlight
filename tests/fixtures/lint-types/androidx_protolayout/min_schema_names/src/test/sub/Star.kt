package test.sub

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun starred() = 1

fun starredPlain() = 1

// The package of the caller has one of this name, too.
@RequiresSchemaVersion(major = 1, minor = 300)
fun noNeed() = 1

class Starred @RequiresSchemaVersion(major = 1, minor = 200) constructor()

object StarredObject {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun make() = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    operator fun invoke() = 1
}

fun callsNoNeed() = noNeed()

annotation class RequiresSchema(val major: Int, val minor: Int)
