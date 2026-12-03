CREATE TABLE core."messageView" (
    "workspaceId" uuid NOT NULL,
    "messageCampaignId" uuid NOT NULL,
    "deliveryId" uuid NOT NULL,
    "eventId" uuid NOT NULL,
    "occurredAt" timestamp with time zone DEFAULT now() NOT NULL,
    "activityClass" character varying DEFAULT 'UNCLASSIFIED'::character varying NOT NULL
);

ALTER TABLE ONLY core."messageView"
    ADD CONSTRAINT "PK_messageView_engagement_key" PRIMARY KEY ("workspaceId", "messageCampaignId", "occurredAt", "eventId");

CREATE TABLE core."shortLinkClick" (
    "workspaceId" uuid NOT NULL,
    "messageCampaignId" uuid NOT NULL,
    "shortLinkId" uuid NOT NULL,
    "deliveryId" uuid NOT NULL,
    "eventId" uuid NOT NULL,
    "occurredAt" timestamp with time zone DEFAULT now() NOT NULL,
    "activityClass" character varying DEFAULT 'UNCLASSIFIED'::character varying NOT NULL
);

ALTER TABLE ONLY core."shortLinkClick"
    ADD CONSTRAINT "PK_shortLinkClick_engagement_key" PRIMARY KEY ("workspaceId", "shortLinkId", "occurredAt", "eventId");
