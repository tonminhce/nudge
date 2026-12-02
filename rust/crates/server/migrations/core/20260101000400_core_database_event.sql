CREATE TABLE core."databaseEvent" (
    id uuid DEFAULT public.uuid_generate_v4() NOT NULL,
    "workspaceId" uuid NOT NULL,
    "batchId" uuid DEFAULT public.uuid_generate_v4() NOT NULL,
    "eventName" character varying NOT NULL,
    "metadataName" character varying,
    "objectNameSingular" character varying,
    "objectMetadataId" uuid,
    action character varying NOT NULL,
    "userId" uuid,
    "actorSource" character varying,
    "workspaceMemberId" uuid,
    payload jsonb NOT NULL,
    status character varying DEFAULT 'PENDING'::character varying NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    "availableAt" timestamp with time zone DEFAULT now() NOT NULL,
    "dispatchedAt" timestamp with time zone,
    "createdAt" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "REL_databaseEvent_batch_event" UNIQUE ("batchId", "eventName")
);

CREATE INDEX "IDX_DATABASE_EVENT_STATUS_AVAILABLE_AT" ON core."databaseEvent" USING btree (status, "availableAt");

CREATE INDEX "IDX_DATABASE_EVENT_WORKSPACE_ID_EVENT_NAME" ON core."databaseEvent" USING btree ("workspaceId", "eventName");
