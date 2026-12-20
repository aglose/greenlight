package fixtures.fragmentviewfieldnotcleared

import android.os.Bundle
import android.view.View
import androidx.fragment.app.Fragment

class GoodFragment : Fragment() {
    private var headerView: View? = null

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        headerView = view
    }

    override fun onDestroyView() {
        headerView = null
        super.onDestroyView()
    }
}

class HelperClearedFragment : Fragment() {
    private var headerView: View? = null

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        headerView = view
    }

    private fun clearViews() { headerView = null }

    override fun onDestroyView() {
        clearViews()
        super.onDestroyView()
    }
}

// Explicit `this.clearViews()` helper and assigning `null` in onViewCreated.
class ExplicitThisFragment : Fragment() {
    private var headerView: View? = null
    override fun onViewCreated(view: View, savedInstanceState: Bundle?) { headerView = view }
    private fun clearViews() { headerView = null }
    override fun onDestroyView() { this.clearViews(); super.onDestroyView() }
}
class NullAssignFragment : Fragment() {
    private var headerView: View? = null
    override fun onViewCreated(view: View, savedInstanceState: Bundle?) { headerView = null }
}
