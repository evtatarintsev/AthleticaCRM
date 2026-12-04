package org.athletica.cabinet.session

import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import kotlinx.coroutines.flow.first
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.ClientId
import org.athletica.cabinet.api.generated.OrgId

/** Выбранный профиль: клиент [clientId] в организации [orgId]. */
@kotlinx.serialization.Serializable
data class ProfileKey(
    /** Организация профиля. */
    val orgId: OrgId,
    /** Клиент профиля. */
    val clientId: ClientId,
)

/** Выбор профиля на устройстве в DataStore [dataStore], как `selectedProfile.ts` веба. */
class ProfileStore(
    private val dataStore: DataStore<Preferences>,
) {
    /** Сохранённый выбор или `null`, если его нет или он испорчен. */
    suspend fun stored(): ProfileKey? =
        dataStore.data.first()[KEY]?.let {
            try {
                Json.decodeFromString(ProfileKey.serializer(), it)
            } catch (e: SerializationException) {
                null
            } catch (e: IllegalArgumentException) {
                null
            }
        }

    /** Запоминает выбор профиля [profile]. */
    suspend fun store(profile: ProfileKey) {
        dataStore.edit { it[KEY] = Json.encodeToString(ProfileKey.serializer(), profile) }
    }

    private companion object {
        /** Ключ выбранного профиля. */
        val KEY = stringPreferencesKey("profile")
    }
}

/** Профиль [selection] из [profiles], если он ещё подключён, иначе первый; `null` — профилей нет. */
fun selectedProfile(
    profiles: List<ClientAppProfileSchema>,
    selection: ProfileKey?,
): ClientAppProfileSchema? = profiles.firstOrNull { it.orgId == selection?.orgId && it.clientId == selection.clientId } ?: profiles.firstOrNull()
