package dev.rustnative.phone;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Text encrypted with a key that never leaves the Android Keystore. The file with the encrypted
 * text is excluded from backups, because no other phone could decrypt it.
 */
final class Secrets {
  private static final String STORE = "AndroidKeyStore";
  private static final String KEY = "rnp_secrets";
  private static final String CIPHER = "AES/GCM/NoPadding";
  private static final int IV_LENGTH = 12;
  private static final int TAG_BITS = 128;

  private Secrets() {}

  private static SharedPreferences file(Context context) {
    return context.getSharedPreferences("rnp_secrets", Context.MODE_PRIVATE);
  }

  private static SecretKey key() throws GeneralSecurityException, IOException {
    KeyStore store = KeyStore.getInstance(STORE);
    store.load(null);
    SecretKey existing = (SecretKey) store.getKey(KEY, null);
    if (existing != null) {
      return existing;
    }
    KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
    generator.init(
        new KeyGenParameterSpec.Builder(
                KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build());
    return generator.generateKey();
  }

  /** The name is authenticated too, so one secret can't be swapped for another in the file. */
  static void save(Context context, String name, String value)
      throws GeneralSecurityException, IOException {
    Cipher cipher = Cipher.getInstance(CIPHER);
    cipher.init(Cipher.ENCRYPT_MODE, key());
    cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
    byte[] hidden = cipher.doFinal(value.getBytes(StandardCharsets.UTF_8));
    byte[] iv = cipher.getIV();
    byte[] stored = new byte[iv.length + hidden.length];
    System.arraycopy(iv, 0, stored, 0, iv.length);
    System.arraycopy(hidden, 0, stored, iv.length, hidden.length);
    boolean written =
        file(context)
            .edit()
            .putString(name, Base64.encodeToString(stored, Base64.NO_WRAP))
            .commit();
    if (!written) {
      throw new IOException("the phone couldn't write the secret");
    }
  }

  static String load(Context context, String name) throws GeneralSecurityException, IOException {
    String stored = file(context).getString(name, null);
    if (stored == null) {
      return null;
    }
    byte[] bytes = Base64.decode(stored, Base64.NO_WRAP);
    Cipher cipher = Cipher.getInstance(CIPHER);
    cipher.init(
        Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(TAG_BITS, bytes, 0, IV_LENGTH));
    cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
    byte[] value = cipher.doFinal(bytes, IV_LENGTH, bytes.length - IV_LENGTH);
    return new String(value, StandardCharsets.UTF_8);
  }

  static void forget(Context context, String name) {
    file(context).edit().remove(name).apply();
  }
}
