package gb.guardedconstructorproperty

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class GuardedConstructorPropertyTest(@set:GuardedBy("this") var constructorLockedSetter: Int)
