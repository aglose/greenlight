package test.pkg

import androidx.annotation.GuardedBy

class Crlf {
	private val lock = Any()

	@GuardedBy("lock")
	private var count = 0

	/* 😀 */ @GuardedBy("lock") var ét = 0

	fun a() { val s = "😀é"; count++ }
	fun b() { /* 漢字 */ synchronized(this) { count++ }; "😀${count}" }
	fun c() {
		"""
			😀 $count
		""".trimIndent()
		this
			.count
			.toString()
	}
}
