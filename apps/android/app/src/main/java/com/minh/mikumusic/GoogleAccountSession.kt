package com.minh.mikumusic

import android.app.Activity
import android.content.Context
import android.util.Base64
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import java.security.SecureRandom
import kotlinx.coroutines.CancellationException

internal object GoogleClientId {
    private val format = Regex("[0-9]+(?:-[A-Za-z0-9_-]+)?\\.apps\\.googleusercontent\\.com")
    fun normalize(value: String): String? = value.trim().takeIf { it.isNotEmpty() && format.matches(it) }
}
internal class GoogleServicesUnavailableException : IllegalStateException("Google Play services are unavailable")

/** Optional display profile, kept in memory. Tokens are never saved or used as authorization. */
object GoogleAccountSession {
    data class Profile(val name: String, val email: String)
    var profile: Profile? = null
        private set
    private const val SETTINGS = "google-account-setup"
    private const val CLIENT_ID = "public-web-client-id"
    private var generation = 0

    fun clientId(context: Context): String = context.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE)
        .getString(CLIENT_ID, null)?.let(GoogleClientId::normalize)
        ?: GoogleClientId.normalize(BuildConfig.GOOGLE_WEB_CLIENT_ID).orEmpty()

    /** Only this public identifier is saved; the app never asks for a client secret. */
    fun configure(context: Context, value: String) {
        val normalized = GoogleClientId.normalize(value)
        require(value.isBlank() || normalized != null) { "Client ID chưa đúng định dạng của Google." }
        val editor = context.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE).edit()
        if (value.isBlank()) editor.remove(CLIENT_ID) else editor.putString(CLIENT_ID, normalized)
        editor.apply()
        generation++
        profile = null
    }

    suspend fun signIn(activity: Activity): Profile {
        val clientId = clientId(activity)
        check(clientId.isNotEmpty()) { "Đăng nhập Google chưa được thiết lập cho bản cài này." }
        if (GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(activity) != ConnectionResult.SUCCESS) {
            throw GoogleServicesUnavailableException()
        }
        val requestGeneration = ++generation
        val random = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val nonce = Base64.encodeToString(random, Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)
        val googleOption = GetSignInWithGoogleOption.Builder(clientId).setNonce(nonce).build()
        val request = GetCredentialRequest.Builder().addCredentialOption(googleOption).build()
        val result = CredentialManager.create(activity).getCredential(activity, request)
        val credential = result.credential
        check(credential is CustomCredential && credential.type in setOf(
            GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL,
            GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_SIWG_CREDENTIAL,
        )) { "Google không trả về hồ sơ tài khoản phù hợp." }
        val google = GoogleIdTokenCredential.createFrom(credential.data)
        // This app has no authenticated server resources. Keep the SDK-provided display
        // profile only; never decode, persist or use the ID token as authorization.
        // An undisclosed email is not a login failure; profile fields are for display only.
        val email = google.email?.takeIf { it.isNotBlank() }.orEmpty()
        val name = google.displayName?.takeIf { it.isNotBlank() }
            ?: email.takeIf { it.isNotBlank() }?.substringBefore('@') ?: "Tài khoản Google"
        if (requestGeneration != generation) throw CancellationException("Account request was replaced")
        return Profile(name, email)
            .also { profile = it }
    }

    suspend fun signOut(context: Context) {
        generation++
        profile = null
        CredentialManager.create(context).clearCredentialState(ClearCredentialStateRequest())
    }
}
