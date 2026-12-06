AT_EMAIL="tokens-$SUFFIX@nudge.test"
AT_NEW_PASSWORD="NewPassword456"
AT_LOGIN_PASSWORD="$PASSWORD"
AT_SERVER_LOG="${ACCOUNT_TOKENS_SERVER_LOG:-}"
AT_HDRS="$(mktemp)"

at_capture() {
  local response
  response="$(curl -s -D "$AT_HDRS" -w $'\n%{http_code}' -X POST "$BASE$1" \
    -H 'content-type: application/json' -H 'x-twenty-session-cookie: 1' \
    -H "origin: $BASE" -d "$2")"
  STATUS="${response##*$'\n'}"
  BODY="${response%$'\n'*}"
}

at_db() {
  e2e_psql_tA "$1" | tr -d '[:space:]'
}

at_absent() {
  [ "$(printf '%s' "$BODY" | grep -c "$1")" = "0" ] && echo 1 || echo 0
}

md_sign_up "$AT_EMAIL" "$PASSWORD"
check "tokens: sign up reset user" 200 "$STATUS"
AT_OWN_WS_ID="$(md_signup_workspace)"
# The dropped REST sign-up was the leg that handed out the opt-in cookie directly, so the session now
# starts the way a returning sign-in starts it: the /auth/tokens exchange over the login token the
# carrier root minted for the workspace it founded.
AT_LOGIN_TOKEN="$(md_signup_login_token)"
at_capture /auth/tokens "{\"loginToken\":\"$AT_LOGIN_TOKEN\",\"workspaceId\":\"$AT_OWN_WS_ID\"}"
check "tokens: exchange establishes the session" 200 "$STATUS"
AT_COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$AT_HDRS" | head -1 | cut -d= -f2)"
check_value "  session cookie captured" "$([ -n "$AT_COOKIE" ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$AT_COOKIE" -H "x-twenty-session-cookie: 1" -H "origin: $BASE"
check "tokens: session live before password change" 200 "$STATUS"
check_value "  identity served over the session" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$AT_EMAIL\"")"

md_reset_link "$AT_EMAIL"
check "tokens: reset link accepted" 200 "$STATUS"
check_value "  success true" "$(printf '%s' "$BODY" | grep -c '"success":true')"

md_reset_link "$AT_EMAIL"
check "tokens: reset link second" 200 "$STATUS"
md_reset_link "$AT_EMAIL"
check "tokens: reset link third" 200 "$STATUS"
md_reset_link "$AT_EMAIL"
check "tokens: reset link throttled" 200 "$STATUS"
check_value "  limit reached code" "$([ "$(error_sub_code)" = "LIMIT_REACHED" ] && echo 1 || echo 0)"
check_value "  throttled call issues no success" "$(at_absent '"success":true')"

sleep 1

AT_RESET_TOKEN=""
if [ -n "$AT_SERVER_LOG" ] && [ -f "$AT_SERVER_LOG" ]; then
  AT_RESET_TOKEN="$(grep -o 'reset-password/[0-9a-f]\{64\}' "$AT_SERVER_LOG" | tail -1 | cut -d/ -f2)"
fi

# The link is only in the log when the in-process email worker runs, which the lane server does not
# start; mint a live PASSWORD_RESET_TOKEN row the same way the verification legs below do.
if [ -z "$AT_RESET_TOKEN" ]; then
  AT_USER_ID="$(at_db "SELECT id FROM core.\"user\" WHERE email = '$AT_EMAIL'")"
  AT_RESET_TOKEN="$(openssl rand -hex 32)"
  AT_RESET_HASH="$(printf '%s' "$AT_RESET_TOKEN" | shasum -a 256 | cut -d' ' -f1)"
  e2e_psql_run -q \
    -c "INSERT INTO core.\"appToken\" (\"userId\", \"workspaceId\", type, value, \"expiresAt\") VALUES ('$AT_USER_ID', '$AT_OWN_WS_ID', 'PASSWORD_RESET_TOKEN', '$AT_RESET_HASH', now() + interval '1 day')"
fi

if [ -n "$AT_RESET_TOKEN" ]; then
  check_value "  reset token live for the happy path" 1

  md_validate_reset "$AT_RESET_TOKEN"
  check "tokens: validate reset token" 200 "$STATUS"
  check_value "  hasPassword true" "$(printf '%s' "$BODY" | grep -c '"hasPassword":true')"
  check_value "  returns the email" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$AT_EMAIL\"")"

  md_update_password "$AT_RESET_TOKEN" "$AT_NEW_PASSWORD"
  check "tokens: update password via reset token" 200 "$STATUS"
  check_value "  update reports success" "$(printf '%s' "$BODY" | grep -c '"success":true')"

  if [ "$STATUS" = "200" ]; then
    AT_LOGIN_PASSWORD="$AT_NEW_PASSWORD"
  fi

  md_current_user -H "cookie: twenty-session=$AT_COOKIE" -H "x-twenty-session-cookie: 1" -H "origin: $BASE"
  check "tokens: sessions revoked on password change" 200 "$STATUS"
  check_value "  revoked session unauthenticated" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

  md_sign_in "$AT_EMAIL" "$PASSWORD"
  check "tokens: old password rejected" 200 "$STATUS"
  check_value "  old password unauthenticated" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"
  check_value "  no login token for the old password" "$([ -z "$(md_login_token_for_workspace "$AT_OWN_WS_ID")" ] && echo 1 || echo 0)"

  md_sign_in "$AT_EMAIL" "$AT_NEW_PASSWORD"
  check "tokens: new password accepted" 200 "$STATUS"
  check_value "  new password mints a login token" "$([ -n "$(md_login_token_for_workspace "$AT_OWN_WS_ID")" ] && echo 1 || echo 0)"

  md_validate_reset "$AT_RESET_TOKEN"
  check "tokens: reset token invalidated after use" 200 "$STATUS"
  check_value "  used token reports forbidden" "$([ "$(error_sub_code)" = "FORBIDDEN_EXCEPTION" ] && echo 1 || echo 0)"
  check_value "  used token issues no node" "$(at_absent '"hasPassword"')"
fi

md_validate_reset "$(printf 'a%.0s' {1..64})"
check "tokens: unknown reset token rejected" 200 "$STATUS"
check_value "  forbidden code" "$([ "$(error_sub_code)" = "FORBIDDEN_EXCEPTION" ] && echo 1 || echo 0)"
check_value "  unknown token issues no node" "$(at_absent '"hasPassword"')"

md_update_password "$(printf 'b%.0s' {1..64})" "$AT_NEW_PASSWORD"
check "tokens: update with unknown token rejected" 200 "$STATUS"
check_value "  unknown update token reports forbidden" "$([ "$(error_sub_code)" = "FORBIDDEN_EXCEPTION" ] && echo 1 || echo 0)"

md_verify_email "ghost-$SUFFIX@nudge.test" "$(printf 'c%.0s' {1..64})"
check "tokens: unknown verification token rejected" 200 "$STATUS"
check_value "  invalid token code" "$([ "$(error_sub_code)" = "INVALID_TOKEN" ] && echo 1 || echo 0)"

AT_USER_ID="$(at_db "SELECT id FROM core.\"user\" WHERE email = '$AT_EMAIL'")"
check_value "  verification subject user found" "$([ -n "$AT_USER_ID" ] && echo 1 || echo 0)"

AT_VERIFY_TOKEN="$(openssl rand -hex 32)"
AT_VERIFY_HASH="$(printf '%s' "$AT_VERIFY_TOKEN" | shasum -a 256 | cut -d' ' -f1)"

e2e_psql_run -q \
  -c "INSERT INTO core.\"appToken\" (\"userId\", type, value, \"expiresAt\", context) VALUES ('$AT_USER_ID', 'EMAIL_VERIFICATION_TOKEN', '$AT_VERIFY_HASH', now() + interval '1 day', '{\"email\":\"$AT_EMAIL\"}')"

md_verify_email "$AT_EMAIL" "$AT_VERIFY_TOKEN"
check "tokens: verification with a real token succeeds" 200 "$STATUS"
AT_VERIFY_LOGIN_TOKEN="$(md_token_field loginToken)"
check_value "  login token issued" "$([ -n "$AT_VERIFY_LOGIN_TOKEN" ] && echo 1 || echo 0)"
check_value "  returns the verified email" "$([ "$(jwt_sub "$AT_VERIFY_LOGIN_TOKEN")" = "$AT_EMAIL" ] && echo 1 || echo 0)"
check_value "  user verified by the endpoint" "$([ "$(at_db "SELECT \"isEmailVerified\" FROM core.\"user\" WHERE email = '$AT_EMAIL'")" = "t" ] && echo 1 || echo 0)"
check_value "  token row consumed" "$([ "$(at_db "SELECT count(*) FROM core.\"appToken\" WHERE \"userId\" = '$AT_USER_ID' AND type = 'EMAIL_VERIFICATION_TOKEN'")" = "0" ] && echo 1 || echo 0)"

md_exchange "$AT_VERIFY_LOGIN_TOKEN"
check "tokens: verified user exchanges the login token" 200 "$STATUS"
check_value "  access token present" "$([ -n "$(md_token_field accessOrWorkspaceAgnosticToken)" ] && echo 1 || echo 0)"

md_verify_email "$AT_EMAIL" "$AT_VERIFY_TOKEN"
check "tokens: replay of a used token rejected" 200 "$STATUS"
check_value "  replay reports already verified" "$([ "$(error_sub_code)" = "EMAIL_ALREADY_VERIFIED" ] && echo 1 || echo 0)"
check_value "  replay issues no login token" "$(at_absent '"loginToken"')"

md_verify_email "$AT_EMAIL" "$(printf 'd%.0s' {1..64})"
check "tokens: verify for verified email rejected" 200 "$STATUS"
check_value "  already verified code" "$([ "$(error_sub_code)" = "EMAIL_ALREADY_VERIFIED" ] && echo 1 || echo 0)"

md_resend_verification "$AT_EMAIL"
check "tokens: resend verification gated" 200 "$STATUS"
check_value "  gated code" "$([ "$(error_sub_code)" = "EMAIL_VERIFICATION_NOT_REQUIRED" ] || [ "$(error_sub_code)" = "EMAIL_ALREADY_VERIFIED" ] && echo 1 || echo 0)"

meta_post "{\"query\":\"query validHash(\$inviteHash: String!){ checkWorkspaceInviteHashIsValid(inviteHash: \$inviteHash){ isValid } }\",\"variables\":{\"inviteHash\":\"not-a-hash-$SUFFIX\"}}"
check "tokens: unknown invite hash invalid" 200 "$STATUS"
check_value "  isValid false" "$(printf '%s' "$BODY" | grep -c '"isValid":false')"

AT_INVITER_EMAIL="inviter-$SUFFIX@nudge.test"
md_sign_up "$AT_INVITER_EMAIL" "$PASSWORD"
check "tokens: inviter signed up" 200 "$STATUS"
AT_INVITER_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
AT_INV_WS_ID="$(md_signup_workspace)"
check_value "  inviter token present" "$([ -n "$AT_INVITER_TOKEN" ] && echo 1 || echo 0)"

AT_INVITE_HASH="$(at_db "SELECT \"inviteHash\" FROM core.\"workspace\" WHERE id = '$AT_INV_WS_ID'")"
check_value "  invite hash present" "$([ -n "$AT_INVITE_HASH" ] && echo 1 || echo 0)"

meta_post "{\"query\":\"query validHash(\$inviteHash: String!){ checkWorkspaceInviteHashIsValid(inviteHash: \$inviteHash){ isValid } }\",\"variables\":{\"inviteHash\":\"$AT_INVITE_HASH\"}}"
check "tokens: invite hash valid" 200 "$STATUS"
check_value "  isValid true" "$(printf '%s' "$BODY" | grep -c '"isValid":true')"

meta_post "{\"query\":\"query inviteWorkspace(\$inviteHash: String!){ findWorkspaceFromInviteHash(inviteHash: \$inviteHash){ id displayName } }\",\"variables\":{\"inviteHash\":\"$AT_INVITE_HASH\"}}"
check "tokens: workspace from invite hash" 200 "$STATUS"
check_value "  returns the workspace id" "$(printf '%s' "$BODY" | grep -c "\"id\":\"$AT_INV_WS_ID\"")"

meta_post "{\"query\":\"query inviteWorkspace(\$inviteHash: String!){ findWorkspaceFromInviteHash(inviteHash: \$inviteHash){ id displayName } }\",\"variables\":{\"inviteHash\":\"not-a-hash-$SUFFIX\"}}"
check "tokens: workspace from unknown hash rejected" 200 "$STATUS"
check_value "  workspace does not exist" "$(printf '%s' "$BODY" | grep -c 'Workspace does not exist')"
check_value "  rejected as invalid input" "$([ "$(error_sub_code)" = "INVALID_INPUT" ] && echo 1 || echo 0)"

post /auth/workspace-invitations "{\"emails\":[\"$AT_EMAIL\"]}"
check "tokens: invitations need auth" 401 "$STATUS"

get /auth/workspace-invitations
check "tokens: invitations list needs auth" 401 "$STATUS"

post /auth/workspace-invitations "{\"emails\":[\"$AT_EMAIL\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: invitation sent" 200 "$STATUS"
check_value "  success true" "$(printf '%s' "$BODY" | grep -c '"success":true')"
check_value "  result carries the email" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$AT_EMAIL\"")"

AT_INVITE_TOKEN="$(at_db "SELECT value FROM core.\"appToken\" WHERE type = 'INVITATION_TOKEN' AND \"workspaceId\" = '$AT_INV_WS_ID' AND context->>'email' = '$AT_EMAIL'")"
check_value "  invitation token stored verbatim" "$([ ${#AT_INVITE_TOKEN} -eq 64 ] && echo 1 || echo 0)"

get /auth/workspace-invitations -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: invitations listed" 200 "$STATUS"
check_value "  one invitation" "$(printf '%s' "$BODY" | grep -c '"invitations":\[{')"
check_value "  token value not leaked" "$(at_absent '"value"')"

post /auth/workspace-invitations "{\"emails\":[\"$AT_EMAIL\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: duplicate invitation reported" 200 "$STATUS"
check_value "  success false" "$(printf '%s' "$BODY" | grep -c '"success":false')"
check_value "  already invited error" "$(printf '%s' "$BODY" | grep -c 'already invited')"

post /auth/workspace-invitations "{\"emails\":[\"$AT_INVITER_EMAIL\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: member invite rejected" 200 "$STATUS"
check_value "  already in workspace error" "$(printf '%s' "$BODY" | grep -c 'already in the workspace')"

post /auth/workspace-invitations "{\"emails\":[\"bad-email\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: malformed invitee rejected" 400 "$STATUS"

post /auth/workspace-invitations "{\"emails\":[\"x-$SUFFIX@nudge.test\",\"x-$SUFFIX@nudge.test\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: duplicate invitees rejected" 400 "$STATUS"

post /auth/workspace-invitations "{\"emails\":[\"y-$SUFFIX@nudge.test\"],\"roleId\":\"$(uuidgen)\"}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: unknown role rejected" 400 "$STATUS"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$(printf 'e%.0s' {1..64})\",\"email\":\"$AT_EMAIL\"}"
check "tokens: accept unknown invitation rejected" 403 "$STATUS"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$AT_INVITE_TOKEN\",\"email\":\"other-$SUFFIX@nudge.test\"}"
check "tokens: accept with wrong email rejected" 403 "$STATUS"
check_value "  email mismatch message" "$(printf '%s' "$BODY" | grep -c 'Email does not match the invitation')"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$AT_INVITE_TOKEN\",\"email\":\"$AT_EMAIL\"}"
check "tokens: invitation accepted" 200 "$STATUS"
check_value "  joins the inviting workspace" "$(printf '%s' "$BODY" | grep -c "\"id\":\"$AT_INV_WS_ID\"")"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$AT_INVITE_TOKEN\",\"email\":\"$AT_EMAIL\"}"
check "tokens: accepted invitation is single use" 403 "$STATUS"

md_sign_in "$AT_EMAIL" "$AT_LOGIN_PASSWORD"
check "tokens: invited user can log in" 200 "$STATUS"
check_value "  login token issued" "$([ -n "$(md_login_token_for_workspace "$AT_INV_WS_ID")" ] && echo 1 || echo 0)"

AT_INVITEE_EMAIL="cookies-$SUFFIX@nudge.test"
post /auth/workspace-invitations "{\"emails\":[\"$AT_INVITEE_EMAIL\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: second invitation sent" 200 "$STATUS"

AT_SECOND_ID="$(at_db "SELECT id FROM core.\"appToken\" WHERE type = 'INVITATION_TOKEN' AND \"workspaceId\" = '$AT_INV_WS_ID' AND context->>'email' = '$AT_INVITEE_EMAIL'")"
AT_SECOND_TOKEN="$(at_db "SELECT value FROM core.\"appToken\" WHERE type = 'INVITATION_TOKEN' AND \"workspaceId\" = '$AT_INV_WS_ID' AND context->>'email' = '$AT_INVITEE_EMAIL'")"

md_resend_invitation "$AT_SECOND_ID" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: invitation resent" 200 "$STATUS"
check_value "  resend success" "$(printf '%s' "$BODY" | grep -c '"success":true')"

AT_SECOND_TOKEN_NEW="$(at_db "SELECT value FROM core.\"appToken\" WHERE type = 'INVITATION_TOKEN' AND \"workspaceId\" = '$AT_INV_WS_ID' AND context->>'email' = '$AT_INVITEE_EMAIL'")"
check_value "  resend rotated the token" "$([ -n "$AT_SECOND_TOKEN_NEW" ] && [ "$AT_SECOND_TOKEN_NEW" != "$AT_SECOND_TOKEN" ] && echo 1 || echo 0)"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$AT_SECOND_TOKEN\",\"email\":\"$AT_INVITEE_EMAIL\"}"
check "tokens: old token rejected after resend" 403 "$STATUS"

post /auth/workspace-invitations/accept "{\"invitationToken\":\"$AT_SECOND_TOKEN_NEW\",\"email\":\"$AT_INVITEE_EMAIL\"}"
check "tokens: new token accepted" 200 "$STATUS"

md_sign_in "$AT_INVITEE_EMAIL" "$PASSWORD"
check "tokens: resent invitee can log in" 200 "$STATUS"
check_value "  invitee login token minted" "$([ -n "$(md_login_token_for_workspace "$AT_INV_WS_ID")" ] && echo 1 || echo 0)"

post /auth/workspace-invitations "{\"emails\":[\"third-$SUFFIX@nudge.test\"]}" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: third invitation sent" 200 "$STATUS"

AT_THIRD_ID="$(at_db "SELECT id FROM core.\"appToken\" WHERE type = 'INVITATION_TOKEN' AND \"workspaceId\" = '$AT_INV_WS_ID' AND context->>'email' = 'third-$SUFFIX@nudge.test'")"

md_delete_invitation "$AT_THIRD_ID" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: invitation revoked" 200 "$STATUS"
check_value "  success string" "$(printf '%s' "$BODY" | grep -c '"deleteWorkspaceInvitation":"success"')"

md_delete_invitation "$AT_THIRD_ID" -H "authorization: Bearer $AT_INVITER_TOKEN"
check "tokens: revoking twice errors" 200 "$STATUS"
check_value "  error string" "$(printf '%s' "$BODY" | grep -c '"deleteWorkspaceInvitation":"error"')"

get /auth/workspace-invitations -H "authorization: Bearer $AT_INVITER_TOKEN"
check_value "  deleted invitation gone" "$(at_absent "third-$SUFFIX@nudge.test")"

rm -f "$AT_HDRS"
