package nonreflectionnewinstancewithclassforname.api
interface Foo
class CustomFactory {
    companion object {
        fun newInstance(): CustomFactory = CustomFactory()
    }
}
