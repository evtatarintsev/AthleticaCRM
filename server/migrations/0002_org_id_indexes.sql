-- Индексы по org_id таблиц, где запросы по организации (сдвиг времён демо-наполнения, `demo::timestamps`)
-- иначе читают таблицу целиком: в baseline у них нет индекса с org_id в начале.

CREATE INDEX idx_domain_events_org ON public.domain_events USING btree (org_id);

CREATE INDEX idx_membership_events_org ON public.membership_events USING btree (org_id);

CREATE INDEX idx_client_notes_org ON public.client_notes USING btree (org_id);

CREATE INDEX idx_subscription_tariffs_org ON public.subscription_tariffs USING btree (org_id);
