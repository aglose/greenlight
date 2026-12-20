package fixtures.unstablecomposelambdacapture

import androidx.compose.runtime.Composable

@Composable
fun SubmitButton(onClick: () -> Unit) {}

@Composable
fun Form(raw: List<String>, submit: (List<String>) -> Unit) {
    val valid = raw.filter { it.isNotBlank() }
    SubmitButton(onClick = { submit(valid) })
}
