package common

interface Named
open class Base
open class Foo : Base(), Named
class Bar : Base()
class Tok(val any: Any)
