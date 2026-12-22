package test.o

import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.expression.RequiresSchemaVersion as `Req Schema`
import androidx.wear.protolayout.expression.RequiresSchemaVersion as `Req`
import androidx.wear.protolayout.expression.RequiresSchemaVersion as Plain

@`Req Schema`(major = 1, minor = 200) fun quoted() = 1
@`Req`(major = 1, minor = 200) fun quoted2() = 1
@Req(major = 1, minor = 200) fun quoted3() = 1
@Plain(major = 1, minor = 200) fun plain() = 1
@`RequiresSchemaVersion`(major = 1, minor = 200) fun ticked() = 1
@RequiresSchemaVersion(`major` = 1, `minor` = 200) fun tickedArgs() = 1
@androidx.wear.protolayout.expression.`RequiresSchemaVersion`(major = 1, minor = 200) fun tickedLast() = 1
@`androidx`.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 200) fun tickedFirst() = 1
class C @`Req`(major = 1, minor = 200) constructor(n: Int) { @`Req`(major = 1, minor = 200) fun f() = 1 }
interface I { @`Req`(major = 1, minor = 200) fun g(): Int }
@RequiresSchemaVersion(major = 1, minor = 200) fun `with space`() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun `in`() = 1
