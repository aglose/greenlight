package test.o

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@`RequiresSchemaVersion`(major = 1, minor = 200) fun ticked() = 1
@RequiresSchemaVersion(`major` = 1, `minor` = 200) fun tickedArgs() = 1
@androidx.wear.protolayout.expression.`RequiresSchemaVersion`(major = 1, minor = 200) fun tickedLast() = 1
@`androidx`.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 200) fun tickedFirst() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun `with space`() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun `in`() = 1
typealias `Q S` = RequiresSchemaVersion
typealias Qs = RequiresSchemaVersion
@`Q S`(major = 1, minor = 200) fun byAlias() = 1
@Qs(major = 1, minor = 200) fun byAlias2() = 1
@`Qs`(major = 1, minor = 200) fun byAlias3() = 1
