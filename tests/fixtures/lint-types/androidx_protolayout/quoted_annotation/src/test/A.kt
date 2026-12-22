package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.o.*
import test.o.`in`

class J : I { override fun g() = 2 }
fun a() { quoted(); quoted2(); quoted3(); plain(); ticked(); tickedArgs(); tickedLast(); tickedFirst(); C(1); C(2).f(); J().g(); `with space`(); `in`(); `plain`(); test.o.plain(); test.o.`plain`() }
@`RequiresSchemaVersion`(major = 1, minor = 200) fun b() = plain()
@RequiresSchemaVersion(`major` = 1, `minor` = 200) fun c() = plain()
@androidx.wear.protolayout.expression.`RequiresSchemaVersion`(major = 1, minor = 200) fun d() = plain()
@`androidx`.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 200) fun e() = plain()
