package com.example.`odd package`

import android.app.Activity
import android.content.Context
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

class Screen : Activity()

suspend fun of(a: Screen, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(a, r) }
suspend fun context(a: Context, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(a, r) }
