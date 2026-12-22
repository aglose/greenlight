package tested

import loader.*
import org.junit.Test

class FooTest {
    @Test fun a() { Class.forName("a.b.FooTest"); }
    @Test fun `with spaces`() { MyVm::class.java.getMethod("sp ace").invoke(null) }
}
