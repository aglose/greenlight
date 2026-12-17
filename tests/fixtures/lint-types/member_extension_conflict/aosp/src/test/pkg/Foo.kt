package test.pkg

import another.pkg.bar

class Foo {
  fun bar() {}
  fun baz() {}
}

fun test(foo: Foo) {
  foo.bar() // Member
  (foo as? Foo?).bar() // Extension
  (foo as Foo?)?.bar() // Member
}
