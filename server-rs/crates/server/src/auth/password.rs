//! Хеши паролей argon2id в формате PHC — совместимо с Kotlin `security/PasswordHasher.kt` (design.md, D11):
//! хеш любой реализации принимает другая.

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use athletica_core::errors::AppError;

/// Память argon2 в КиБ — 19 МиБ, минимум OWASP 2024, как `PasswordConfig.memory`.
const MEMORY_KIB: u32 = 19_456;
/// Число проходов, как `PasswordConfig.iterations`.
const ITERATIONS: u32 = 2;
/// Степень параллелизма, как `PasswordConfig.parallelism`.
const PARALLELISM: u32 = 1;
/// Длина хеша в байтах, как `PasswordConfig.hashLength`.
const HASH_LENGTH: usize = 32;

/// Хеш пароля [password] со случайной 16-байтной солью:
/// `$argon2id$v=19$m=19456,t=2,p=1$<соль base64>$<хеш base64>`.
pub fn password_hash(password: &str) -> Result<String, AppError> {
    let params = Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, Some(HASH_LENGTH))
        .map_err(|err| anyhow::anyhow!("argon2 params: {err}"))?;
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| anyhow::anyhow!("argon2 hash: {err}"))?;
    Ok(hash.to_string())
}

/// Совпадает ли пароль [password] с хешем [stored]; хеш не argon2id или не разбирается — `false`, как в Kotlin.
/// Параметры (память, проходы, длина) берутся из самого хеша.
pub fn password_matches(password: &str, stored: &str) -> bool {
    PasswordHash::new(stored).is_ok_and(|hash| {
        hash.algorithm == argon2::ARGON2ID_IDENT
            && Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_has_kotlin_format_and_verifies() {
        let hash = password_hash("Пароль-123").unwrap();
        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{hash}"
        );
        let parts: Vec<_> = hash.split('$').collect();
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[4].len(), 22, "соль 16 байт без паддинга");
        assert_eq!(parts[5].len(), 43, "хеш 32 байта без паддинга");
        assert!(password_matches("Пароль-123", &hash));
        assert!(!password_matches("пароль-123", &hash));
        assert_ne!(hash, password_hash("Пароль-123").unwrap());
    }

    #[test]
    fn garbage_and_other_algorithms_do_not_match() {
        assert!(!password_matches("x", "not-a-hash"));
        assert!(!password_matches("x", ""));
        let argon2i = "$argon2i$v=19$m=16,t=2,p=1$c29tZXNhbHQ$0g2yXQFYSL4ElS3WeAhOxw";
        assert!(!password_matches("password", argon2i));
    }
}
