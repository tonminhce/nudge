ALTER TABLE core."user"
    ADD COLUMN IF NOT EXISTS "timeZone" character varying DEFAULT 'system'::character varying NOT NULL,
    ADD COLUMN IF NOT EXISTS "dateFormat" character varying DEFAULT 'SYSTEM'::character varying NOT NULL,
    ADD COLUMN IF NOT EXISTS "timeFormat" character varying DEFAULT 'SYSTEM'::character varying NOT NULL,
    ADD COLUMN IF NOT EXISTS "numberFormat" character varying DEFAULT 'SYSTEM'::character varying NOT NULL,
    ADD COLUMN IF NOT EXISTS "colorScheme" character varying DEFAULT 'System'::character varying NOT NULL,
    ADD COLUMN IF NOT EXISTS "uiScale" character varying DEFAULT 'Default'::character varying NOT NULL;
