package com.example

import android.app.Activity
import android.app.backup.BackupAgent
import android.app.backup.BackupDataInput
import android.app.backup.BackupDataOutput
import android.content.Context
import android.content.MutableContextWrapper
import android.os.ParcelFileDescriptor
import androidx.credentials.CreateRestoreCredentialRequest
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetPasswordOption
import androidx.credentials.GetRestoreCredentialOption

suspend fun rawActivity(activity: Activity, request: GetCredentialRequest) {
    val manager = CredentialManager.create(activity)
    manager.getCredential(activity, request)
}

suspend fun wrapper(activity: Activity, request: GetCredentialRequest) {
    val manager = CredentialManager.create(activity)
    val wrapper = MutableContextWrapper(activity)
    manager.getCredential(wrapper, request)
}

suspend fun wrapperAsContext(activity: Activity, request: GetCredentialRequest) {
    val manager = CredentialManager.create(activity)
    val context: Context = MutableContextWrapper(activity)
    manager.getCredential(context, request)
}

class MyBackupAgent : BackupAgent() {
    override fun onBackup(oldState: ParcelFileDescriptor?, data: BackupDataOutput?, newState: ParcelFileDescriptor?) {}

    override fun onRestore(data: BackupDataInput?, appVersionCode: Int, newState: ParcelFileDescriptor?) {}

    suspend fun restoreFromOpaqueRequest(request: GetCredentialRequest) {
        val manager = CredentialManager.create(this)
        manager.getCredential(this, request)
    }
}

suspend fun saveAndRestore(activity: Activity, appContext: Context, json: String) {
    val manager = CredentialManager.create(appContext)
    manager.createCredential(activity, CreateRestoreCredentialRequest(json))
    val createReq = CreateRestoreCredentialRequest(json, isCloudBackupEnabled = false)
    manager.createCredential(request = createReq, context = appContext)
    val getReq = GetCredentialRequest(listOf(GetRestoreCredentialOption(json)))
    manager.getCredential(activity, getReq)
    val builtReq = GetCredentialRequest.Builder().addCredentialOption(GetRestoreCredentialOption(json)).build()
    manager.getCredential(appContext, builtReq)
}

suspend fun mixed(activity: Activity, json: String) {
    val manager = CredentialManager.create(activity)
    val request = GetCredentialRequest(listOf(GetRestoreCredentialOption(json), GetPasswordOption()))
    manager.getCredential(activity, request)
}
