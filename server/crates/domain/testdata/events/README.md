# Payload доменных событий

Эталоны `domain_events.payload` событий, которые пишет `domain::events` и разбирает шина событий
(`server::workers::events`). Формат — запись прежнего Kotlin-сервера (design.md, D12): эталоны сверялись с ним в
обе стороны, пока реализации сосуществовали, и заморожены вместе с остальными эталонами (`server/README.md`,
«Эталоны Kotlin»). Читают их `events::tests` (запись совпадает с эталоном) и тесты воркеров `server::workers::{events, memberships}`.
