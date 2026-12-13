package test.pkg

import androidx.compose.material3.Kit
import androidx.compose.material3.Toolbox

class Holder(val toolbox: Toolbox)

fun Screen(holder: Holder) {
    Toolbox().Text("x")
    Kit.Button("x")
    val toolbox: Toolbox = Toolbox()
    toolbox.Text("x")
    val inferred = Toolbox()
    inferred.Text("x")
    holder.toolbox.Text("x")
    Toolbox.Button("x")
}