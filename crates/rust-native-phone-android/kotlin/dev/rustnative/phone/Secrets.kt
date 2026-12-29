package dev.rustnative.phone

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.IOException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** The key stays in the Android Keystore. Its encrypted preferences are excluded from backups. */
internal object Secrets {
    private const val STORE = "AndroidKeyStore"
    private const val KEY = "rnp_secrets"
    private const val CIPHER = "AES/GCM/NoPadding"
    private const val IV_LENGTH = 12
    private const val TAG_BITS = 128

    private fun file(context: Context) = context.getSharedPreferences(KEY, Context.MODE_PRIVATE)

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(STORE)
        store.load(null)
        val existing = store.getKey(KEY, null) as SecretKey?
        if (existing != null) return existing

        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder(KEY, purposes)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        generator.init(spec)
        return generator.generateKey()
    }

    /** Authenticate the name too, so secrets can't be swapped in the file. */
    @JvmStatic
    fun save(context: Context, name: String, value: String) {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        cipher.updateAAD(name.toByteArray())
        val stored = cipher.iv + cipher.doFinal(value.toByteArray())
        val encoded = Base64.encodeToString(stored, Base64.NO_WRAP)
        if (!file(context).edit().putString(name, encoded).commit()) {
            throw IOException("the phone couldn't write the secret")
        }
    }

    @JvmStatic
    fun load(context: Context, name: String): String? {
        val stored = file(context).getString(name, null) ?: return null
        val bytes = Base64.decode(stored, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(CIPHER)
        val spec = GCMParameterSpec(TAG_BITS, bytes, 0, IV_LENGTH)
        cipher.init(Cipher.DECRYPT_MODE, key(), spec)
        cipher.updateAAD(name.toByteArray())
        return cipher.doFinal(bytes, IV_LENGTH, bytes.size - IV_LENGTH).decodeToString()
    }

    @JvmStatic
    fun forget(context: Context, name: String) {
        file(context).edit().remove(name).apply()
    }
}
