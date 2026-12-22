package test.bomcrlf

import android.annotation.SuppressLint
import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

/* é */ @Composable @RemoteComposable fun `é ü`(é: String = "😀😀", modifier: RemoteModifier = RemoteModifier, b: Any = LocalDensity) { val x = "é😀" + LocalDensity; /* 😀 */ LocalContext }

@Composable
@RemoteComposable
fun f(
	x: Int,
	m	:	RemoteModifier	=	RemoteModifier . Companion,
) {
	val s = """
		é ${ LocalDensity }
	"""
	// LocalDensity
	/* LocalContext */ LocalDensity // LocalContext
	val t = "LocalDensity \$LocalDensity \${LocalContext}"
}
