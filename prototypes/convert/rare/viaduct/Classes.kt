package viaduct.api

@StableApi
class A { fun mkInner() = 1; class B { fun makeDeep(): Int { fun mkLocal() = 2; return 1 } }; companion object { fun makeIt() = 1 } }

@viaduct.apiannotations.StableApi
fun makeQualified() = 1

@Other
class C { fun mkInner() = 1; @StableApi fun mkMarked() = 2 }

fun mkPlain() = 1
