ALTER TABLE business_processes
    ADD COLUMN published_draft_revision bigint
        CHECK (published_draft_revision BETWEEN 0 AND draft_revision);

UPDATE business_processes AS p
SET published_draft_revision = publication.draft_revision
FROM (
    SELECT org_id, entity_id, MAX((data->>'draftRevision')::bigint) AS draft_revision
    FROM audit_logs
    WHERE entity_type = 'business_process' AND data ? 'draftRevision'
    GROUP BY org_id, entity_id
) AS publication
WHERE (p.org_id, p.id) = (publication.org_id, publication.entity_id);
