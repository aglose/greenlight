@file:Suppress("unused", "NewApi")

package nonreflectionnewinstancewithclassforname.keeptest
import nonreflectionnewinstancewithclassforname.api.Foo
import nonreflectionnewinstancewithclassforname.api.CustomFactory

fun testNonReflectionNewInstance() {
    // Class.forName should be reported because CustomFactory.newInstance is not a reflection call
    Class.forName("com.example.FooImpl")
    CustomFactory.newInstance()
}
