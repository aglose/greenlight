package com.ex

fun Foo.bar() {}

fun inTest(f: Foo) {
    f.qux()
    f.bar()
}
