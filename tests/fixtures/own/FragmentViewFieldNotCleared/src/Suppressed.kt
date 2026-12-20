package fixtures.fragmentviewfieldnotcleared

import android.os.Bundle
import android.view.View
import androidx.fragment.app.Fragment

@Suppress("FragmentViewFieldNotCleared")
class SuppressedFragment : Fragment() {
    private var headerView: View? = null

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        headerView = view
    }
}
