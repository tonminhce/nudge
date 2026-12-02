| field | reference type | port type before | port type after | match |
| --- | --- | --- | --- | --- |
| Task.status | TaskStatusEnum | String | TaskStatusEnum | YES |
| CallRecording.status | CallRecordingStatusEnum! | String | CallRecordingStatusEnum! | YES |
| CallRecording.recordingRequestStatus | CallRecordingRecordingRequestStatusEnum! | String | CallRecordingRecordingRequestStatusEnum! | YES |
| WorkflowRun.status | WorkflowRunStatusEnum! | String | WorkflowRunStatusEnum! | YES |
| MessageCampaign.status | MessageCampaignStatusEnum! | String | MessageCampaignStatusEnum! | YES |
| WorkspaceMember.dateFormat | WorkspaceMemberDateFormatEnum! | String | WorkspaceMemberDateFormatEnum! | YES |
| WorkspaceMember.timeFormat | WorkspaceMemberTimeFormatEnum! | String | WorkspaceMemberTimeFormatEnum! | YES |
| WorkspaceMember.numberFormat | WorkspaceMemberNumberFormatEnum! | String | WorkspaceMemberNumberFormatEnum! | YES |
| Blocklist.scope | BlocklistScopeEnum! | String | BlocklistScopeEnum! | YES |
| MessageParticipant.role | MessageParticipantRoleEnum! | String | MessageParticipantRoleEnum! | YES |
| Attachment.fileCategory | AttachmentFileCategoryEnum! | String | AttachmentFileCategoryEnum! | YES |
| AgentChatThread.conversationType | AgentChatThreadConversationTypeEnum! | String | AgentChatThreadConversationTypeEnum! | YES |
| CalendarEventParticipant.responseStatus | CalendarEventParticipantResponseStatusEnum! | String | CalendarEventParticipantResponseStatusEnum! | YES |
| MessageChannelMessageAssociation.direction | MessageChannelMessageAssociationDirectionEnum! | String | MessageChannelMessageAssociationDirectionEnum! | YES |
| Opportunity.stage | OpportunityStageEnum! | String | OpportunityStageEnum! | YES |

Chain match (type name + wrapper + leaf kind) on 15 of 15 fields.

Leaf kinds after the fix:
- Task.status reference=[{"kind": "ENUM", "name": "TaskStatusEnum"}] port=[{"kind": "ENUM", "name": "TaskStatusEnum"}]
- CallRecording.status reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CallRecordingStatusEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CallRecordingStatusEnum"}]
- CallRecording.recordingRequestStatus reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CallRecordingRecordingRequestStatusEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CallRecordingRecordingRequestStatusEnum"}]
- WorkflowRun.status reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkflowRunStatusEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkflowRunStatusEnum"}]
- MessageCampaign.status reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageCampaignStatusEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageCampaignStatusEnum"}]
- WorkspaceMember.dateFormat reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberDateFormatEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberDateFormatEnum"}]
- WorkspaceMember.timeFormat reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberTimeFormatEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberTimeFormatEnum"}]
- WorkspaceMember.numberFormat reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberNumberFormatEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "WorkspaceMemberNumberFormatEnum"}]
- Blocklist.scope reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "BlocklistScopeEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "BlocklistScopeEnum"}]
- MessageParticipant.role reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageParticipantRoleEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageParticipantRoleEnum"}]
- Attachment.fileCategory reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "AttachmentFileCategoryEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "AttachmentFileCategoryEnum"}]
- AgentChatThread.conversationType reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "AgentChatThreadConversationTypeEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "AgentChatThreadConversationTypeEnum"}]
- CalendarEventParticipant.responseStatus reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CalendarEventParticipantResponseStatusEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "CalendarEventParticipantResponseStatusEnum"}]
- MessageChannelMessageAssociation.direction reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageChannelMessageAssociationDirectionEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "MessageChannelMessageAssociationDirectionEnum"}]
- Opportunity.stage reference=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "OpportunityStageEnum"}] port=[{"kind": "NON_NULL", "name": null}, {"kind": "ENUM", "name": "OpportunityStageEnum"}]
