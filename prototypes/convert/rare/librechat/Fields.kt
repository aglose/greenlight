package a

fun a() {
    TextField(value = v, onValueChange = {}, visualTransformation = PasswordVisualTransformation())
    TextField(value = v, visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password))
    TextField(value = v, visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword))
    TextField(value = v, visualTransformation = if (a) VisualTransformation.None else PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done))
    TextField(value = v, visualTransformation = PasswordVisualTransformation(), keyboardOptions = MaskedSecretKeyboardOptions)
    TextField(value = v, visualTransformation = VisualTransformation.None)
}
