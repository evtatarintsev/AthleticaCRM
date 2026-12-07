//! Пересборка при новой миграции: `sqlx::migrate!` сам следит только за изменением уже встроенных файлов.

fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}
