package network.columba.app.rns.backend.py.callbacks

fun interface Callback { fun f() }
interface Plain
@network.columba.app.rns.api.annotation.ReflectivelyKept
fun interface Kept { fun f() }
@Other fun interface NotKept { fun f() }
