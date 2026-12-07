//! Генератор случайных чисел демо-наполнения — побитовая копия `kotlin.random.Random(seed)` (`XorWowRandom`)
//! и тех методов `Random` и коллекций Kotlin, которыми пользуется `DemoData`: одно зерно даёт в Rust и Kotlin
//! одну и ту же организацию (эталон — `tests/fixtures/kotlin_demo.json`).

use athletica_core::errors::AppError;

/// `XorWowRandom` Kotlin: состояние Xorwow и счётчик Вейля.
#[derive(Debug, Clone)]
pub struct DemoRandom {
    /// Слова состояния Xorwow.
    x: i32,
    /// Второе слово.
    y: i32,
    /// Третье слово.
    z: i32,
    /// Четвёртое слово.
    w: i32,
    /// Пятое слово.
    v: i32,
    /// Счётчик Вейля.
    addend: i32,
}

impl DemoRandom {
    /// Генератор с зерном [seed] — `Random(seed: Long)`; для неотрицательного `Int` совпадает с `Random(seed: Int)`.
    pub fn new(seed: i64) -> Self {
        #[allow(clippy::cast_possible_truncation, reason = "Long.toInt() Kotlin")]
        let (seed1, seed2) = (seed as i32, (seed >> 32) as i32);
        let mut random = Self {
            x: seed1,
            y: seed2,
            z: 0,
            w: 0,
            v: !seed1,
            addend: (seed1 << 10) ^ ushr(seed2, 4),
        };
        (0..64).for_each(|_| {
            random.next_int();
        });
        random
    }

    /// Следующее 32-битное значение — `nextInt()`.
    pub fn next_int(&mut self) -> i32 {
        let mut t = self.x;
        t ^= ushr(t, 2);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362_437);
        t.wrapping_add(self.addend)
    }

    /// Старшие [count] бит следующего значения — `nextBits`; значение берётся и при `count == 0`, как в Kotlin.
    fn next_bits(&mut self, count: u32) -> i32 {
        let value = self.next_int();
        if count == 0 {
            0
        } else {
            ushr(value, 32 - count)
        }
    }

    /// Число из `[from, until)` — `nextInt(from, until)`; пустой диапазон — ошибка, как исключение Kotlin.
    pub fn next_in(&mut self, from: i32, until: i32) -> Result<i32, AppError> {
        let n = until.wrapping_sub(from);
        if n <= 0 {
            return Err(AppError::Internal(anyhow::anyhow!(
                "пустой диапазон случайного числа {from}..{until}"
            )));
        }
        let value = if u32::try_from(n).is_ok_and(u32::is_power_of_two) {
            self.next_bits(31 - n.leading_zeros())
        } else {
            loop {
                let bits = ushr(self.next_int(), 1);
                let value = bits % n;
                if bits.wrapping_sub(value).wrapping_add(n - 1) >= 0 {
                    break value;
                }
            }
        };
        Ok(from + value)
    }

    /// Число из `[0, until)` — `nextInt(until)`.
    pub fn next_below(&mut self, until: i32) -> Result<i32, AppError> {
        self.next_in(0, until)
    }

    /// Случайный признак — `nextBoolean()`.
    pub fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    /// Число из `[0, 1)` — `nextDouble()`.
    pub fn next_double(&mut self) -> f64 {
        let high = i64::from(self.next_bits(26));
        let low = i64::from(self.next_bits(27));
        #[allow(
            clippy::cast_precision_loss,
            reason = "53 бита представимы в f64 точно"
        )]
        let value = ((high << 27) + low) as f64 / (1_i64 << 53) as f64;
        value
    }

    /// Случайный элемент [items] — `List.random(random)`; пустой список — ошибка.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Result<&'a T, AppError> {
        let index = self.next_below(len(items))?;
        Ok(&items[usize::try_from(index).unwrap_or_default()])
    }

    /// Случайный элемент [items] или `None` для пустого — `randomOrNull(random)`.
    pub fn pick_or_none<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }
        self.pick(items).ok()
    }

    /// Копия [items] в случайном порядке — `shuffled(random)` (Фишер — Йетс от конца).
    pub fn shuffled<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut result = items.to_vec();
        for i in (1..result.len()).rev() {
            let bound = i32::try_from(i + 1).unwrap_or(i32::MAX);
            let j = self.next_below(bound).unwrap_or_default();
            result.swap(i, usize::try_from(j).unwrap_or_default());
        }
        result
    }
}

/// Логический сдвиг вправо `ushr` Kotlin.
fn ushr(value: i32, count: u32) -> i32 {
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap,
        reason = "битовое представление Int"
    )]
    let shifted = ((value as u32) >> count) as i32;
    shifted
}

/// Длина [items] как `Int` Kotlin.
fn len<T>(items: &[T]) -> i32 {
    i32::try_from(items.len()).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// Последовательность `Random(42)` эталона `kotlin_demo.json`: те же вызовы дают те же значения.
    #[test]
    fn sequence_equals_kotlin_random() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/kotlin_demo.json")).unwrap();
        let expected: Vec<i64> = fixture["random42"]
            .as_array()
            .unwrap()
            .iter()
            .map(|it| it.as_i64().unwrap())
            .collect();
        let mut random = DemoRandom::new(42);
        let mut actual = Vec::new();
        actual.extend((0..5).map(|_| i64::from(random.next_int())));
        actual.extend((0..5).map(|_| i64::from(random.next_below(7).unwrap())));
        actual.extend((0..5).map(|_| i64::from(random.next_in(10, 1000).unwrap())));
        actual.extend((0..5).map(|_| {
            #[allow(clippy::cast_possible_wrap)]
            let bits = random.next_double().to_bits() as i64;
            bits
        }));
        actual.extend((0..5).map(|_| i64::from(random.next_bool())));
        actual.extend(random.shuffled(&(1..=10).collect::<Vec<i64>>()));
        actual.push(i64::from(random.next_below(16).unwrap()));
        actual.push(i64::from(random.next_below(1).unwrap()));
        actual.push(i64::from(random.next_int()));
        assert_eq!(actual, expected);
    }
}
