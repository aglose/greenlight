package test.o

import androidx.wear.protolayout.expression.RequiresSchemaVersion

object Obj { @RequiresSchemaVersion(major = 1, minor = 200) fun f() = 1 }
class Cls @RequiresSchemaVersion(major = 1, minor = 200) constructor()
@RequiresSchemaVersion(major = 1, minor = 200) fun far() = 1
