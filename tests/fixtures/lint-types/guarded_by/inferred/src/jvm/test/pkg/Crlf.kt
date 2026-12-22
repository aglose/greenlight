package test.pkg.crlf

import androidx.annotation.GuardedBy

/* é日本 */ class Crlf {
	@GuardedBy("this") private var ü = 1
	/* 😀 */ @GuardedBy("nope") fun f() { /* 😀é */ `ü`; val s = "😀 ${ü}"; "日本".let { ü } }
	fun g() { `f`(); this . f ( ); this@Crlf
		.f()
		this
			?.f()
	}
}
