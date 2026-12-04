package org.athletica.cabinet.session

import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import java.security.GeneralSecurityException
import kotlin.io.encoding.Base64

/** Пара токенов мобильного входа: [accessToken] для запросов, [refreshToken] для продления сеанса. */
@kotlinx.serialization.Serializable
data class Tokens(
    /** Токен доступа, уходит в `Authorization: Bearer`. */
    val accessToken: String,
    /** Токен продления сеанса для `mobile/refresh`. */
    val refreshToken: String,
)

/** Шифрование записи сеанса; в приложении — ключом Android Keystore, в тестах — подменой. */
interface TokenCipher {
    /** Шифрует [plain]; результат несёт всё нужное для расшифровки. */
    fun encrypt(plain: ByteArray): ByteArray

    /** Расшифровывает [encrypted]; неверные данные или ключ — [GeneralSecurityException]. */
    fun decrypt(encrypted: ByteArray): ByteArray
}

/**
 * Сеанс устройства в DataStore [dataStore]: токены зашифрованы [cipher]. Запись, которую не удалось
 * расшифровать или разобрать (переустановка, сброс Keystore, порча), считается отсутствием сеанса.
 */
class SessionStore(
    private val dataStore: DataStore<Preferences>,
    private val cipher: TokenCipher,
) {
    /** Текущий сеанс: токены или `null`, если не вошли. */
    val tokens: Flow<Tokens?> = dataStore.data.map { it[KEY]?.let(::decode) }

    /** Токены сеанса сейчас. */
    suspend fun current(): Tokens? = tokens.first()

    /** Сохраняет токены [tokens] нового или продлённого сеанса. */
    suspend fun save(tokens: Tokens) {
        val encrypted = cipher.encrypt(Json.encodeToString(Tokens.serializer(), tokens).encodeToByteArray())
        dataStore.edit { it[KEY] = Base64.encode(encrypted) }
    }

    /** Удаляет сеанс с устройства. */
    suspend fun clear() {
        dataStore.edit { it.remove(KEY) }
    }

    /** Токены из записи [stored] или `null`, если запись не расшифровывается или не разбирается. */
    private fun decode(stored: String): Tokens? =
        try {
            Json.decodeFromString(Tokens.serializer(), cipher.decrypt(Base64.decode(stored)).decodeToString())
        } catch (e: GeneralSecurityException) {
            null
        } catch (e: IllegalArgumentException) {
            null
        } catch (e: SerializationException) {
            null
        }

    private companion object {
        /** Ключ записи сеанса. */
        val KEY = stringPreferencesKey("session")
    }
}
