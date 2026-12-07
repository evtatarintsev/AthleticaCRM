# Payload доменных событий

Эталоны `domain_events.payload` событий, которые пишет Rust (`domain::events`), а обрабатывает воркер Kotlin
(design.md, D12). Читают их оба теста формата: `events::tests` в Rust (запись совпадает с эталоном) и
`RustEventPayloadsTest` в Kotlin (`DomainEventBus` разбирает эталон в событие и записывает его так же).
