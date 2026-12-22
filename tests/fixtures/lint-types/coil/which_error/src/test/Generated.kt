package test.generated

import android.widget.ImageView
import coil3.load
import test.R

// The command line has no generated R class: the argument has no type there.
fun f(view: ImageView, url: String) {
    view.load(url) { error(R.drawable.broken) }
    view.load(url) { error(test.R.drawable.broken) }
    view.load(url) { error(android.R.drawable.ic_delete) }
}
