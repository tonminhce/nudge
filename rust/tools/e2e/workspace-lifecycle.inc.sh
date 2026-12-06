WL_EMAIL="ws-$SUFFIX@nudge.test"
WL_SUBDOMAIN="nudge-ws-$SUFFIX"
WL_ORIGIN="http://localhost:3000"

md_sign_up "$WL_EMAIL" "$PASSWORD"
check "wl admin sign up" 200 "$STATUS"
WL_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
WL_FIRST_WORKSPACE="$(md_signup_workspace)"
# The carrier response names the workspace but not the user, so the founder id is read back from the
# token the root returned.
md_current_user -H "authorization: Bearer $WL_TOKEN"
WL_USER_ID="$(md_current_user_id)"
check_value "  wl admin token" "$([ -n "$WL_TOKEN" ] && echo 1 || echo 0)"
check_value "  wl admin user id" "$([ -n "$WL_USER_ID" ] && echo 1 || echo 0)"

post /auth/workspace "{\"displayName\":\"WL Second\",\"subdomain\":\"$WL_SUBDOMAIN-2\"}" -H "authorization: Bearer $WL_TOKEN"
check "create second workspace" 201 "$STATUS"
WL_LOGIN_TOKEN="$(extract loginToken)"
WL_SECOND_WORKSPACE="$(printf '%s' "$BODY" | grep -o '"workspace":{"id":"[^"]*"' | cut -d'"' -f6)"
check_value "  workspace login token" "$([ -n "$WL_LOGIN_TOKEN" ] && echo 1 || echo 0)"
check_value "  second workspace id" "$([ -n "$WL_SECOND_WORKSPACE" ] && echo 1 || echo 0)"
check_value "  workspace ids differ" "$([ "$WL_SECOND_WORKSPACE" != "$WL_FIRST_WORKSPACE" ] && echo 1 || echo 0)"

post /auth/workspace "{\"displayName\":\"WL Second\",\"subdomain\":\"$WL_SUBDOMAIN-2\"}" -H "authorization: Bearer $WL_TOKEN"
check "second workspace subdomain taken" 400 "$STATUS"
check_value "  taken error code" "$([ "$(error_code)" = "SUBDOMAIN_ALREADY_TAKEN" ] && echo 1 || echo 0)"

post /auth/workspace "{\"displayName\":\"WL Bad\",\"subdomain\":\"api-reserved\"}" -H "authorization: Bearer $WL_TOKEN"
check "reserved subdomain rejected" 400 "$STATUS"
check_value "  invalid error code" "$([ "$(error_code)" = "SUBDOMAIN_NOT_VALID" ] && echo 1 || echo 0)"

post /auth/workspace "{\"subdomain\":\"$WL_SUBDOMAIN-3\"}" -H "authorization: Bearer $WL_TOKEN"
check "workspace name required" 400 "$STATUS"

post /auth/workspace "{\"displayName\":\"WL Second\"}"
check "workspace creation needs auth" 401 "$STATUS"

md_exchange "$WL_LOGIN_TOKEN"
check "exchange tokens for second workspace" 200 "$STATUS"
WL_SECOND_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
check_value "  second workspace token" "$([ -n "$WL_SECOND_TOKEN" ] && echo 1 || echo 0)"

# currentWorkspace is the carrier for this claim: it reads only core.workspace, so it resolves the
# token's workspace before activation, where currentUser cannot (its body needs the workspace schema).
md_current_workspace -H "authorization: Bearer $WL_SECOND_TOKEN"
check "me shows the second workspace" 200 "$STATUS"
check_value "  second workspace in me" "$(printf '%s' "$BODY" | grep -c "\"currentWorkspace\":{\"id\":\"$WL_SECOND_WORKSPACE\"}")"

md_get_roles -H "authorization: Bearer $WL_SECOND_TOKEN"
check "roles empty before activation" 200 "$STATUS"
check_value "  no roles yet" "$(printf '%s' "$BODY" | grep -c '"getRoles":\[\]')"

md_activate_workspace "WL Second" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "activate second workspace" 200 "$STATUS"
check_value "  activation status" "$(printf '%s' "$BODY" | grep -c '"activationStatus":"CREATED"')"

md_activate_workspace "WL Second" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "activation is idempotent" 200 "$STATUS"

md_get_roles -H "authorization: Bearer $WL_SECOND_TOKEN"
check "roles after activation" 200 "$STATUS"
check_value "  admin role seeded" "$(printf '%s' "$BODY" | grep -c '"label":"Admin"')"
check_value "  member role seeded" "$(printf '%s' "$BODY" | grep -c '"label":"Member"')"
check_value "  custom application role seeded" "$(printf '%s' "$BODY" | grep -c '"label":"Workspace Custom Application"')"

WL_OTHER_EMAIL="ws-other-$SUFFIX@nudge.test"

md_sign_up "$WL_OTHER_EMAIL" "$PASSWORD"
check "wl other user sign up" 200 "$STATUS"
WL_OTHER_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
WL_OTHER_WORKSPACE="$(md_signup_workspace)"
md_current_user -H "authorization: Bearer $WL_OTHER_TOKEN"
WL_OTHER_USER="$(md_current_user_id)"
check_value "  other user present" "$([ -n "$WL_OTHER_USER" ] && echo 1 || echo 0)"

# /auth/impersonate is dropped; these legs now ride the impersonate metadata carrier, which answers
# HTTP 200 and carries each refusal in errors[].extensions, so the leg keeps its decision by naming
# the surviving code/subCode/message rather than the REST status.
md_impersonate_refuse "$WL_OTHER_USER" "$WL_SECOND_WORKSPACE"
check "impersonation start needs auth" 200 "$STATUS"
check_value "  unauthenticated frame" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_impersonate_refuse "$WL_OTHER_USER" "$WL_SECOND_WORKSPACE" -H "authorization: Bearer $WL_TOKEN"
check "impersonation without the admin role denied" 200 "$STATUS"
check_value "  permission message" "$(printf '%s' "$BODY" | grep -c 'do not have permission to impersonate')"

md_impersonate_refuse "$(uuidgen)" "$WL_SECOND_WORKSPACE" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "unknown target user workspace" 200 "$STATUS"
check_value "  target missing subCode" "$([ "$(error_sub_code)" = "USER_WORKSPACE_NOT_FOUND" ] && echo 1 || echo 0)"

md_impersonate_refuse "$WL_USER_ID" "$WL_SECOND_WORKSPACE" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "admin context reaches the self check" 200 "$STATUS"
check_value "  self impersonation message" "$(printf '%s' "$BODY" | grep -c 'cannot impersonate themselves')"

md_impersonate_refuse "$WL_OTHER_USER" "$WL_OTHER_WORKSPACE" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "server level impersonation denied" 200 "$STATUS"
check_value "  server level message" "$(printf '%s' "$BODY" | grep -c 'Server level impersonation not allowed')"

md_impersonate_refuse "$WL_OTHER_USER" "$WL_OTHER_WORKSPACE" -H "authorization: Bearer $WL_OTHER_TOKEN"
check "non admin cannot impersonate" 200 "$STATUS"
check_value "  permission message" "$(printf '%s' "$BODY" | grep -c 'do not have permission to impersonate')"

post /auth/stop-impersonation "{}"
check "stop impersonation needs auth" 401 "$STATUS"

post /auth/stop-impersonation "{}" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "stop without impersonation denied" 403 "$STATUS"
check_value "  not impersonating message" "$(printf '%s' "$BODY" | grep -c 'Not currently impersonating')"

post /auth/impersonation/tokens "{\"loginToken\":\"garbage\",\"workspaceId\":\"$WL_SECOND_WORKSPACE\"}"
check "impersonation exchange rejects garbage" 401 "$STATUS"

md_get_roles -H "authorization: Bearer $WL_SECOND_TOKEN"
WL_ADMIN_ROLE_ID="$(printf '%s' "$BODY" | grep -o '{"id":"[^"]*","label":"Admin"' | cut -d'"' -f4)"
plus_one_year="$(date -u -v+1y "+%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || date -u -d "+1 year" "+%Y-%m-%dT%H:%M:%SZ")"

md_create_api_key "wl key" "$plus_one_year" "$WL_ADMIN_ROLE_ID" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "wl api key created" 200 "$STATUS"
check_value "  wl create answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
WL_API_KEY_ID="$(printf '%s' "$BODY" | grep -o '"createApiKey":{[^}]*}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
check_value "  wl key id present" "$([ -n "$WL_API_KEY_ID" ] && echo 1 || echo 0)"

md_api_key_token "$WL_API_KEY_ID" "$plus_one_year" -H "authorization: Bearer $WL_SECOND_TOKEN"
check "wl api key token minted" 200 "$STATUS"
WL_API_KEY_TOKEN="$(md_token_field generateApiKeyToken)"
check_value "  wl api key token present" "$([ -n "$WL_API_KEY_TOKEN" ] && echo 1 || echo 0)"

md_impersonate_refuse "$WL_USER_ID" "$WL_SECOND_WORKSPACE" -H "authorization: Bearer $WL_API_KEY_TOKEN"
check "api keys cannot impersonate" 200 "$STATUS"
check_value "  api key message" "$(printf '%s' "$BODY" | grep -c "Can't impersonate user via api key")"

WL_COOKIE_EMAIL="ws-cookie-$SUFFIX@nudge.test"
WL_COOKIE_SUBDOMAIN="nudge-ws-cookie-$SUFFIX"

md_sign_up "$WL_COOKIE_EMAIL" "$PASSWORD"
check "wl cookie sign up" 200 "$STATUS"
WL_COOKIE_SIGNUP_WS="$(md_signup_workspace)"
# The cookie now arrives on the exchange rather than on sign-up: the carrier root founds the account
# and hands back its login token, and the still-mounted /auth/tokens route issues the opt-in session.
post_cookie_flow /auth/tokens "{\"loginToken\":\"$(md_signup_login_token)\",\"workspaceId\":\"$WL_COOKIE_SIGNUP_WS\"}" -H "origin: $WL_ORIGIN"
check "wl cookie exchange establishes the session" 200 "$STATUS"
WL_SESSION_COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
check_value "  wl cookie session issued" "$([ -n "$WL_SESSION_COOKIE" ] && echo 1 || echo 0)"

post_cookie_flow /auth/workspace "{\"displayName\":\"WL Cookie Second\",\"subdomain\":\"$WL_COOKIE_SUBDOMAIN-2\"}" -H "cookie: twenty-session=$WL_SESSION_COOKIE" -H "origin: $WL_ORIGIN"
check "cookie session creates a workspace" 201 "$STATUS"
WL_COOKIE_LOGIN_TOKEN="$(extract loginToken)"
WL_COOKIE_WORKSPACE="$(printf '%s' "$BODY" | grep -o '"workspace":{"id":"[^"]*"' | cut -d'"' -f6)"
check_value "  cookie flow login token" "$([ -n "$WL_COOKIE_LOGIN_TOKEN" ] && echo 1 || echo 0)"

post_cookie_flow /auth/tokens "{\"loginToken\":\"$WL_COOKIE_LOGIN_TOKEN\",\"workspaceId\":\"$WL_COOKIE_WORKSPACE\"}" -H "cookie: twenty-session=$WL_SESSION_COOKIE" -H "origin: $WL_ORIGIN"
check "cookie flow exchange into second workspace" 200 "$STATUS"
WL_COOKIE_NEW_SESSION="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
check_value "  replacement cookie issued" "$([ -n "$WL_COOKIE_NEW_SESSION" ] && echo 1 || echo 0)"

md_current_workspace -H "cookie: twenty-session=$WL_COOKIE_NEW_SESSION" -H "$SESSION_OPT_IN" -H "origin: $WL_ORIGIN"
check "cookie me shows the second workspace" 200 "$STATUS"
check_value "  cookie second workspace in me" "$(printf '%s' "$BODY" | grep -c "\"currentWorkspace\":{\"id\":\"$WL_COOKIE_WORKSPACE\"}")"

post_cookie_flow /auth/stop-impersonation "{}" -H "cookie: twenty-session=$WL_COOKIE_NEW_SESSION" -H "origin: $WL_ORIGIN"
check "cookie stop without impersonation denied" 403 "$STATUS"
check_value "  cookie not impersonating message" "$(printf '%s' "$BODY" | grep -c 'Not currently impersonating')"
