ALTER TABLE core."user"
    DROP COLUMN IF EXISTS "timeZone",
    DROP COLUMN IF EXISTS "dateFormat",
    DROP COLUMN IF EXISTS "timeFormat",
    DROP COLUMN IF EXISTS "numberFormat",
    DROP COLUMN IF EXISTS "colorScheme",
    DROP COLUMN IF EXISTS "uiScale";
