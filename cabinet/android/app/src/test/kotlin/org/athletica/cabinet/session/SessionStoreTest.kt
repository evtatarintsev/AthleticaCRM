package org.athletica.cabinet.session

import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.PreferenceDataStoreFactory
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.test.runTest
import java.io.File
import java.nio.file.Files
import java.security.GeneralSecurityException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** Подмена Keystore: «шифрует» приписанной меткой и отвергает данные без неё. */
class FakeCipher : TokenCipher {
    override fun encrypt(plain: ByteArray): ByteArray = MARK + plain

    override fun decrypt(encrypted: ByteArray): ByteArray {
        if (!encrypted.take(MARK.size).toByteArray().contentEquals(MARK)) {
            throw GeneralSecurityException("не наша запись")
        }
        return encrypted.drop(MARK.size).toByteArray()
    }

    private companion object {
        /** Метка «зашифрованной» записи. */
        val MARK = "enc:".encodeToByteArray()
    }
}

/** DataStore во временном файле, живущий в [scope]. */
fun testDataStore(scope: CoroutineScope): DataStore<Preferences> {
    val dir = Files.createTempDirectory("cabinet").toFile()
    return PreferenceDataStoreFactory.create(scope = scope) { File(dir, "test.preferences_pb") }
}

class SessionStoreTest {
    @Test
    fun `записали — прочитали`() =
        runTest {
            val store = SessionStore(testDataStore(backgroundScope), FakeCipher())

            store.save(Tokens("access", "refresh"))

            assertEquals(Tokens("access", "refresh"), store.current())
        }

    @Test
    fun `очистка удаляет сеанс`() =
        runTest {
            val store = SessionStore(testDataStore(backgroundScope), FakeCipher())
            store.save(Tokens("access", "refresh"))

            store.clear()

            assertNull(store.current())
        }

    @Test
    fun `битые данные — нет сеанса`() =
        runTest {
            val dataStore = testDataStore(backgroundScope)
            val store = SessionStore(dataStore, FakeCipher())
            val key = stringPreferencesKey("session")

            dataStore.edit { it[key] = "не base64 !" }
            assertNull(store.current())

            dataStore.edit { it[key] = "Z2FyYmFnZQ==" }
            assertNull(store.current())
        }
}
