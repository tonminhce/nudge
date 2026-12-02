ALTER TABLE core."databaseEvent"
    ADD COLUMN IF NOT EXISTS "actorSource" character varying;
