-- Хранимый баланс клиента (аванс минус долги по продажам): списку клиентов, фильтру «должники» и сортировке
-- по балансу не нужно суммировать проводки на каждый запрос. Пишет только главная книга
-- (`domain::ledger`, `Ledger::persist`) в той же транзакции, что проводки; см. `docs/ledger.md`.

ALTER TABLE public.clients ADD COLUMN balance numeric(18,2) DEFAULT 0 NOT NULL;

COMMENT ON COLUMN public.clients.balance IS
    'Только для чтения: пишет только domain::ledger (Ledger::persist). Равна -SUM проводок счетов advance и receivable клиента.';

UPDATE public.clients c
   SET balance = b.balance
  FROM (SELECT a.org_id, a.client_id, -SUM(p.amount) AS balance
          FROM public.ledger_accounts a JOIN public.ledger_postings p ON p.account_id = a.id
         WHERE a.kind IN ('advance', 'receivable')
         GROUP BY a.org_id, a.client_id) b
 WHERE c.org_id = b.org_id AND c.id = b.client_id;
