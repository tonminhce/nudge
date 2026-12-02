| core DTO field | reference /graphql | port /graphql | matches |
| --- | --- | --- | --- |
| Task.status | TaskStatusEnum | String | NO |
| CallRecording.status | CallRecordingStatusEnum! | String | NO |
| CallRecording.recordingRequestStatus | CallRecordingRecordingRequestStatusEnum! | String | NO |
| WorkflowRun.status | WorkflowRunStatusEnum! | String | NO |
| MessageCampaign.status | MessageCampaignStatusEnum! | String | NO |
| WorkspaceMember.dateFormat | WorkspaceMemberDateFormatEnum! | String | NO |
| WorkspaceMember.timeFormat | WorkspaceMemberTimeFormatEnum! | String | NO |
| WorkspaceMember.numberFormat | WorkspaceMemberNumberFormatEnum! | String | NO |
| Blocklist.scope | BlocklistScopeEnum! | String | NO |
| MessageParticipant.role | MessageParticipantRoleEnum! | String | NO |
| Attachment.fileCategory | AttachmentFileCategoryEnum! | String | NO |
| AgentChatThread.conversationType | AgentChatThreadConversationTypeEnum! | String | NO |
| CalendarEventParticipant.responseStatus | CalendarEventParticipantResponseStatusEnum! | String | NO |

Probe field set ref vs port:
 ref keys: ['agentChatThreadTargets', 'attachments', 'createdAt', 'createdBy', 'deletedAt', 'id', 'name', 'noteTargets', 'position', 'searchVector', 'taskTargets', 'timelineActivities', 'updatedAt', 'updatedBy']
 port keys: ['id', 'name']
 missing on port: ['agentChatThreadTargets', 'attachments', 'createdAt', 'createdBy', 'deletedAt', 'noteTargets', 'position', 'searchVector', 'taskTargets', 'timelineActivities', 'updatedAt', 'updatedBy']
