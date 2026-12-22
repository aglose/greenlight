package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.o.*
import test.o.`in`

fun a() { byAlias(); byAlias2(); byAlias3();  ticked(); tickedArgs(); tickedLast(); tickedFirst(); `with space`(); `in`(); }
@`RequiresSchemaVersion`(major = 1, minor = 200) fun b() = ticked()
@RequiresSchemaVersion(`major` = 1, `minor` = 200) fun c() = ticked()
@androidx.wear.protolayout.expression.`RequiresSchemaVersion`(major = 1, minor = 200) fun d() = ticked()
@`androidx`.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 200) fun e() = ticked()
