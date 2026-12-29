ALTER TABLE moderation_flags ADD COLUMN details jsonb NOT NULL DEFAULT '{}';
ALTER TABLE moderation_flags ADD COLUMN resolved_at timestamptz;
ALTER TABLE moderation_flags ADD COLUMN resolved_by uuid REFERENCES users(id) ON DELETE SET NULL;
CREATE INDEX moderation_flags_queue ON moderation_flags (created_at DESC,id DESC) WHERE status='new';
