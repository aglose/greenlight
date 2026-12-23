package com.other

import android.app.Application
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import com.example.Host

suspend fun host(m: CredentialManager, r: GetCredentialRequest, h: Host) = m.getCredential(h, r)

suspend fun another(m: CredentialManager, r: GetCredentialRequest, a: Application) = m.getCredential(a, r)
