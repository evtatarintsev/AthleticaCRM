-- Посещения «пришёл» клиента: подзапрос неоплаченных занятий списка клиентов (`read::clients`) и карточка
-- (`read::clients::unpaid_sessions`) читают их только из индекса, без строк таблицы с другими отметками.

CREATE INDEX idx_session_attendance_present ON public.session_attendance USING btree (client_id, session_id)
    WHERE presence = 'present';
