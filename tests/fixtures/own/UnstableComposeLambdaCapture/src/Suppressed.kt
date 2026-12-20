package fixtures.unstablecomposelambdacapture

import androidx.compose.runtime.Composable

@Composable
fun SubmitButton2(onClick: () -> Unit) {}

@Suppress("UnstableComposeLambdaCapture")
@Composable
fun Suppressed(raw: List<String>, submit: (List<String>) -> Unit) {
    val valid = raw.filter { it.isNotBlank() }
    SubmitButton2(onClick = { submit(valid) })
}
