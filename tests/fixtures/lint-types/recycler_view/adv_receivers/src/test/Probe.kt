package test

import androidx.recyclerview.widget.RecyclerView
import android.view.View
class Binder {
    fun setTitle(s: String) {}
    fun executePendingBindings() {}
}
class Holder(v: View) : RecyclerView.ViewHolder(v) {
    @JvmField val dataBinder = Binder()
}
abstract class Row : RecyclerView.Adapter<Holder>() {
    override fun onBindViewHolder(holder: Holder, position: Int) {
        if (position < 0) {
            holder.dataBinder.setTitle("bad")
            return
        }
        holder.dataBinder.setTitle("good")
        holder.dataBinder.executePendingBindings()
    }
}
