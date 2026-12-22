package named

import common.Foo

// Lint reads the name as a type of a Java file, where `java.lang` is imported.
class Imported {
    fun string() = Class.forName("String").getMethod("length")

    fun integer() = Class.forName("Integer").getMethod("intValue")

    fun nested() = Class.forName("Thread.State").getMethod("name")

    fun annotation() = Class.forName("Override").getMethod("value")

    fun variable() = Class.forName("var").getMethod("m")
}

class NotImported {
    fun other() = Class.forName("Strings").getMethod("length")

    fun lowerCase() = Class.forName("string").getMethod("length")

    fun list() = Class.forName("List").getMethod("size")

    fun ofJavaLang() = Class.forName("java.lang.String").getMethod("length")

    fun qualified() = Class.forName("common.Foo").getMethod("m")
}

// A method that is called `<init>` is a constructor.
class Constructors {
    fun looked() = Foo::class.java.getMethod("<init>")

    fun declared() = Foo::class.java.getDeclaredMethod("<init>", String::class.java)

    fun invoked() = Foo::class.java.getMethod("<init>").invoke(null)

    fun other() = Foo::class.java.getMethod("init")
}
