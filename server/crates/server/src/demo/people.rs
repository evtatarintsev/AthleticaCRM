//! Вымышленные люди наполнения — `DemoPeople.kt`: имена, даты рождения, телефоны с несуществующим кодом и
//! почта в зарезервированном домене.

use athletica_core::enums::Gender;
use athletica_core::errors::AppError;
use jiff::ToSpan;
use jiff::civil::Date;

use super::random::DemoRandom;

/// Вымышленный человек: полное имя [name], пол [gender] и фамилия латиницей для почты.
#[derive(Debug, Clone)]
pub(super) struct DemoPerson {
    /// Фамилия и имя.
    pub name: String,
    /// Пол, согласованный с именем и фамилией.
    pub gender: Gender,
    /// Фамилия латиницей для адреса почты.
    pub latin_surname: String,
}

/// Фамилии в мужской форме с транслитерацией для адресов почты.
const SURNAMES: [(&str, &str); 60] = [
    ("Иванов", "ivanov"),
    ("Смирнов", "smirnov"),
    ("Кузнецов", "kuznetsov"),
    ("Попов", "popov"),
    ("Васильев", "vasiliev"),
    ("Петров", "petrov"),
    ("Соколов", "sokolov"),
    ("Михайлов", "mikhailov"),
    ("Новиков", "novikov"),
    ("Фёдоров", "fedorov"),
    ("Морозов", "morozov"),
    ("Волков", "volkov"),
    ("Алексеев", "alekseev"),
    ("Лебедев", "lebedev"),
    ("Семёнов", "semenov"),
    ("Егоров", "egorov"),
    ("Павлов", "pavlov"),
    ("Козлов", "kozlov"),
    ("Степанов", "stepanov"),
    ("Николаев", "nikolaev"),
    ("Орлов", "orlov"),
    ("Андреев", "andreev"),
    ("Макаров", "makarov"),
    ("Никитин", "nikitin"),
    ("Захаров", "zakharov"),
    ("Зайцев", "zaitsev"),
    ("Соловьёв", "soloviev"),
    ("Борисов", "borisov"),
    ("Яковлев", "yakovlev"),
    ("Григорьев", "grigoriev"),
    ("Романов", "romanov"),
    ("Воробьёв", "vorobiev"),
    ("Сергеев", "sergeev"),
    ("Кузьмин", "kuzmin"),
    ("Фролов", "frolov"),
    ("Александров", "aleksandrov"),
    ("Дмитриев", "dmitriev"),
    ("Королёв", "korolev"),
    ("Гусев", "gusev"),
    ("Киселёв", "kiselev"),
    ("Ильин", "ilin"),
    ("Максимов", "maksimov"),
    ("Поляков", "polyakov"),
    ("Сорокин", "sorokin"),
    ("Виноградов", "vinogradov"),
    ("Ковалёв", "kovalev"),
    ("Белов", "belov"),
    ("Медведев", "medvedev"),
    ("Антонов", "antonov"),
    ("Тарасов", "tarasov"),
    ("Жуков", "zhukov"),
    ("Баранов", "baranov"),
    ("Филиппов", "filippov"),
    ("Комаров", "komarov"),
    ("Давыдов", "davydov"),
    ("Беляев", "belyaev"),
    ("Герасимов", "gerasimov"),
    ("Богданов", "bogdanov"),
    ("Осипов", "osipov"),
    ("Сидоров", "sidorov"),
];

/// Мужские имена.
const MALE_NAMES: [&str; 30] = [
    "Александр",
    "Дмитрий",
    "Максим",
    "Сергей",
    "Андрей",
    "Алексей",
    "Артём",
    "Илья",
    "Кирилл",
    "Михаил",
    "Никита",
    "Матвей",
    "Роман",
    "Егор",
    "Арсений",
    "Иван",
    "Денис",
    "Евгений",
    "Тимофей",
    "Владимир",
    "Павел",
    "Глеб",
    "Марк",
    "Лев",
    "Фёдор",
    "Даниил",
    "Степан",
    "Николай",
    "Ярослав",
    "Григорий",
];

/// Женские имена.
const FEMALE_NAMES: [&str; 30] = [
    "Анастасия",
    "Мария",
    "Анна",
    "Виктория",
    "Екатерина",
    "Наталья",
    "Марина",
    "Полина",
    "Дарья",
    "Алиса",
    "Ксения",
    "Елизавета",
    "Софья",
    "Варвара",
    "Вероника",
    "Ольга",
    "Татьяна",
    "Юлия",
    "Ирина",
    "Алина",
    "Ева",
    "Милана",
    "Арина",
    "Валерия",
    "Кристина",
    "Светлана",
    "Елена",
    "Василиса",
    "Ульяна",
    "Таисия",
];

/// Заметки о клиенте, как их пишут администраторы.
const NOTES: [&str; 10] = [
    "Просили звонить после 18:00",
    "Есть аллергия на цитрусовые, учитывать на сборах",
    "Приводит младшего брата, интересуются второй группой",
    "Хочет перейти на утренние занятия",
    "Пришли по рекомендации знакомых",
    "Нужна справка для школы о посещении",
    "Предпочитает оплату картой",
    "После травмы колена, нагрузку согласовать с тренером",
    "Интересуется индивидуальными тренировками",
    "Родители просят присылать фото с соревнований",
];

impl DemoRandom {
    /// Случайный вымышленный человек: имя и фамилия согласованы с полом.
    pub(super) fn person(&mut self) -> Result<DemoPerson, AppError> {
        let gender = if self.next_bool() {
            Gender::Male
        } else {
            Gender::Female
        };
        let (surname, latin) = *self.pick(&SURNAMES)?;
        Ok(match gender {
            Gender::Male => DemoPerson {
                name: format!("{surname} {}", self.pick(&MALE_NAMES)?),
                gender,
                latin_surname: latin.to_owned(),
            },
            Gender::Female => DemoPerson {
                name: format!("{surname}а {}", self.pick(&FEMALE_NAMES)?),
                gender,
                latin_surname: format!("{latin}a"),
            },
        })
    }

    /// Дата рождения человека возрастом от [min_age] до [max_age] лет на дату [today].
    pub(super) fn birthday(
        &mut self,
        today: Date,
        min_age: i32,
        max_age: i32,
    ) -> Result<Date, AppError> {
        let days = self.next_in(min_age * 365, max_age * 365)?;
        Ok(today.saturating_sub(days.days()))
    }

    /// Телефон с несуществующим кодом `+7 000`, чтобы ни один номер не указывал на реального человека.
    pub(super) fn phone(&mut self) -> Result<String, AppError> {
        Ok(format!(
            "+7 000 {}-{}-{}",
            self.digits(3)?,
            self.digits(2)?,
            self.digits(2)?
        ))
    }

    /// Строка из [count] случайных цифр.
    fn digits(&mut self, count: usize) -> Result<String, AppError> {
        (0..count)
            .map(|_| self.next_below(10).map(|it| it.to_string()))
            .collect()
    }

    /// Адрес почты человека [person] в зарезервированном домене `example.com`.
    pub(super) fn email(&mut self, person: &DemoPerson) -> Result<String, AppError> {
        Ok(format!(
            "{}{}@example.com",
            person.latin_surname,
            self.next_in(10, 1000)?
        ))
    }

    /// Случайная заметка о клиенте.
    pub(super) fn note(&mut self) -> Result<&'static str, AppError> {
        self.pick(&NOTES).copied()
    }
}
