CREATE TABLE core."queueJob" (
    id uuid DEFAULT public.uuid_generate_v4() NOT NULL,
    queue character varying NOT NULL,
    name character varying NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    status character varying DEFAULT 'waiting'::character varying NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    "maxAttempts" integer DEFAULT 1 NOT NULL,
    priority integer DEFAULT 5 NOT NULL,
    "backoffType" character varying,
    "backoffDelayMilliseconds" bigint,
    "backoffJitter" double precision,
    "dedupeKey" character varying,
    "isSystemJob" boolean DEFAULT false NOT NULL,
    "workspaceId" uuid,
    "applicationUniversalIdentifier" uuid,
    "broadcastTo" jsonb,
    "groupKey" character varying,
    "leaseToken" character varying,
    "workerId" character varying,
    "stalledCount" integer DEFAULT 0 NOT NULL,
    progress double precision,
    "failedReason" text,
    "returnValue" text,
    "runAt" timestamp with time zone DEFAULT now() NOT NULL,
    "lockedAt" timestamp with time zone,
    "startedAt" timestamp with time zone,
    "finishedAt" timestamp with time zone,
    "createdAt" timestamp with time zone DEFAULT now() NOT NULL,
    "updatedAt" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "PK_queueJob_id" PRIMARY KEY (id),
    CONSTRAINT "CHK_queueJob_status" CHECK (status IN ('waiting', 'delayed', 'active', 'prioritized', 'waiting-children', 'completed', 'failed')),
    CONSTRAINT "CHK_queueJob_attempts_non_negative" CHECK (attempts >= 0),
    CONSTRAINT "CHK_queueJob_max_attempts_positive" CHECK ("maxAttempts" >= 1)
);

CREATE UNIQUE INDEX "UQ_queueJob_queue_dedupeKey_active" ON core."queueJob" (queue, "dedupeKey") WHERE "dedupeKey" IS NOT NULL AND status IN ('waiting', 'delayed');

CREATE INDEX "IDX_queueJob_claim" ON core."queueJob" (queue, priority ASC, "runAt" ASC, "createdAt" ASC) WHERE status IN ('waiting', 'delayed', 'prioritized');

CREATE INDEX "IDX_queueJob_stale" ON core."queueJob" ("lockedAt" ASC) WHERE status = 'active';

CREATE INDEX "IDX_queueJob_retention" ON core."queueJob" (queue, status, "finishedAt" DESC) WHERE status IN ('completed', 'failed');

CREATE INDEX "IDX_queueJob_workspace" ON core."queueJob" ("workspaceId", queue, status);
