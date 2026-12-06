#!/usr/bin/env bash
set -uo pipefail

BASE="${BASE:-http://127.0.0.1:3000}"
SUFFIX="${SUFFIX:-$(date +%s)}"
EMAIL="${EMAIL:-founder-$SUFFIX@nudge.test}"
PASSWORD="${PASSWORD:-SuperSecret123}"
EXPECT_ROTATED_REUSE="${EXPECT_ROTATED_REUSE:-200}"
E2E_DATABASE_NAME="${E2E_DATABASE_NAME:-default}"

e2e_psql_tA() {
  if [ -n "${E2E_DATABASE_URL:-}" ]; then
    psql "$E2E_DATABASE_URL" -tAc "$1"
  else
    docker exec "${E2E_DATABASE_CONTAINER:-infra-db-1}" psql -U postgres \
      -d "${E2E_DATABASE_NAME:-default}" -tAc "$1"
  fi
}

e2e_psql_run() {
  if [ -n "${E2E_DATABASE_URL:-}" ]; then
    psql "$E2E_DATABASE_URL" "$@"
  else
    docker exec "${E2E_DATABASE_CONTAINER:-infra-db-1}" psql -U postgres \
      -d "${E2E_DATABASE_NAME:-default}" "$@"
  fi
}

results=0
failures=0
STATUS=""
BODY=""

post() {
  local response
  response="$(curl -s -w $'\n%{http_code}' -X POST "$BASE$1" "${@:3}" \
    -H 'content-type: application/json' -d "$2")"
  STATUS="${response##*$'\n'}"
  BODY="${response%$'\n'*}"
}

get() {
  local response
  response="$(curl -s -w $'\n%{http_code}' "$BASE$1" "${@:2}")"
  STATUS="${response##*$'\n'}"
  BODY="${response%$'\n'*}"
}

meta_post() {
  local response
  response="$(curl -s -w $'\n%{http_code}' -X POST "$BASE/metadata" \
    -H 'content-type: application/json' "${@:2}" -d "$1")"
  STATUS="${response##*$'\n'}"
  BODY="${response%$'\n'*}"
}

# The metadata plane always answers HTTP 200 and carries the failure inside errors[], so a leg
# that moves off REST /auth/** keeps its decision by naming the error code instead of the status.
graphql_error_code() {
  printf '%s' "$BODY" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4
}

md_token_field() {
  printf '%s' "$BODY" | grep -o "\"$1\":{\"token\":\"[^\"]*\"" | head -1 | cut -d'"' -f6
}

md_login_token_for_workspace() {
  printf '%s' "$BODY" \
    | grep -o "\"id\":\"$1\",\"displayName\":\"[^\"]*\",\"loginToken\":\"[^\"]*\"" \
    | sed -n 's/.*"loginToken":"\([^"]*\)".*/\1/p'
}

CHECK_USER_QUERY='{"query":"query($email: String!) { checkUserExists(email: $email) { exists availableWorkspacesCount isEmailVerified } }","variables":{"email":"%s"}}'
CURRENT_USER_QUERY='{"query":"query { currentUser { id email currentWorkspace { id subdomain } workspaces { id } } }"}'
SIGN_IN_QUERY='{"query":"mutation($email: String!, $password: String!) { signIn(email: $email, password: $password) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } availableWorkspaces { availableWorkspacesForSignIn { id displayName loginToken } } } }","variables":{"email":"%s","password":"%s"}}'
EXCHANGE_QUERY='{"query":"mutation($loginToken: String!, $origin: String!) { getAuthTokensFromLoginToken(loginToken: $loginToken, origin: $origin) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }","variables":{"loginToken":"%s","origin":"%s"}}'
SSO_EXCHANGE_QUERY='{"query":"mutation($ssoExchangeToken: String!) { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: $ssoExchangeToken) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }","variables":{"ssoExchangeToken":"%s"}}'
OTP_TOKENS_QUERY='{"query":"mutation($loginToken: String!, $otp: String!, $origin: String!) { getAuthTokensFromOTP(loginToken: $loginToken, otp: $otp, origin: $origin) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }","variables":{"loginToken":"%s","otp":"%s","origin":"%s"}}'
RECOVERY_TOKENS_QUERY='{"query":"mutation($loginToken: String!, $recoveryCode: String!, $origin: String!) { getAuthTokensFromTwoFactorAuthenticationRecoveryCode(loginToken: $loginToken, recoveryCode: $recoveryCode, origin: $origin) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } provisioningUri isTwoFactorAuthenticationReset } }","variables":{"loginToken":"%s","recoveryCode":"%s","origin":"%s"}}'
LOGIN_TOKEN_QUERY='{"query":"mutation($email: String!, $password: String!, $origin: String!) { getLoginTokenFromCredentials(email: $email, password: $password, origin: $origin) { loginToken { token expiresAt } } }","variables":{"email":"%s","password":"%s","origin":"%s"}}'
RENEW_QUERY='{"query":"mutation($appToken: String!) { renewToken(appToken: $appToken) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }","variables":{"appToken":"%s"}}'
SIGN_OUT_QUERY='{"query":"mutation($refreshToken: String) { signOut(refreshToken: $refreshToken) }","variables":{"refreshToken":"%s"}}'
PROVISION_QUERY='{"query":"mutation($loginToken: String!, $origin: String!) { initiateOTPProvisioning(loginToken: $loginToken, origin: $origin) { uri } }","variables":{"loginToken":"%s","origin":"%s"}}'
# The carrier the reference uses to found an account. Six arguments, all non-null, measured on the
# reference's own Mutation root: the workspace display name and subdomain are NOT among them (those
# belong to signUpInNewWorkspace), so a workspace founded here gets the server's derived labels.
SIGN_UP_QUERY='{"query":"mutation($email: String!, $password: String!, $captchaToken: String!, $locale: String!, $verifyEmailRedirectPath: String!, $affiliatePartnerName: String!) { signUp(email: $email, password: $password, captchaToken: $captchaToken, locale: $locale, verifyEmailRedirectPath: $verifyEmailRedirectPath, affiliatePartnerName: $affiliatePartnerName) { tokens { accessOrWorkspaceAgnosticToken { token } } availableWorkspaces { availableWorkspacesForSignUp { id loginToken } } } }","variables":{"email":"%s","password":"%s","captchaToken":"","locale":"en","verifyEmailRedirectPath":"/verify","affiliatePartnerName":""}}'
GET_ROLES_QUERY='{"query":"query { getRoles { id label } }"}'
RESEND_INVITATION_QUERY='{"query":"mutation($appTokenId: String!) { resendWorkspaceInvitation(appTokenId: $appTokenId) { success errors result { id email roleId expiresAt } } }","variables":{"appTokenId":"%s"}}'
RESET_LINK_QUERY='{"query":"mutation($email: String!) { emailPasswordResetLink(email: $email) { success } }","variables":{"email":"%s"}}'
VALIDATE_RESET_QUERY='{"query":"query($passwordResetToken: String!) { validatePasswordResetToken(passwordResetToken: $passwordResetToken) { id email hasPassword } }","variables":{"passwordResetToken":"%s"}}'
UPDATE_PASSWORD_QUERY='{"query":"mutation($passwordResetToken: String!, $newPassword: String!) { updatePasswordViaResetToken(passwordResetToken: $passwordResetToken, newPassword: $newPassword) { success } }","variables":{"passwordResetToken":"%s","newPassword":"%s"}}'
RESEND_VERIFICATION_QUERY='{"query":"mutation($email: String!, $origin: String!) { resendEmailVerificationToken(email: $email, origin: $origin) { success } }","variables":{"email":"%s","origin":"%s"}}'
VERIFY_EMAIL_QUERY='{"query":"mutation($email: String!, $emailVerificationToken: String!, $origin: String!) { verifyEmailAndGetLoginToken(email: $email, emailVerificationToken: $emailVerificationToken, origin: $origin) { loginToken { token expiresAt } workspaceUrls { subdomainUrl } } }","variables":{"email":"%s","emailVerificationToken":"%s","origin":"%s"}}'
# The metadata plane accepts one root per document, so the identity legs carry their own selections:
# currentWorkspace resolves the token's workspace even before its schema exists, currentUserSessions
# is where the impersonation flag lives now that the REST authContext node is gone.
CURRENT_WORKSPACE_QUERY='{"query":"query { currentWorkspace { id } }"}'
CURRENT_SESSIONS_QUERY='{"query":"query { currentUserSessions { id isImpersonating isCurrent } }"}'
# The metadata carriers of the dropped REST /auth/api-keys, /auth/api-keys/token,
# /auth/workspace-invitations/delete, /auth/otp/backup-codes/status and /auth/otp/method/delete
# routes. The argument names and required-ness are the reference's own schema, read from its
# validation refusals in ../rust/parity/auth-transport-2/drop-4-2026-12-05/ref-carrier-signatures.txt.
CREATE_API_KEY_QUERY='{"query":"mutation($input: CreateApiKeyInput!) { createApiKey(input: $input) { id name expiresAt } }","variables":{"input":{"name":"%s","expiresAt":"%s","roleId":"%s"}}}'
API_KEY_TOKEN_QUERY='{"query":"mutation($apiKeyId: UUID!, $expiresAt: String!) { generateApiKeyToken(apiKeyId: $apiKeyId, expiresAt: $expiresAt) { token } }","variables":{"apiKeyId":"%s","expiresAt":"%s"}}'
REVOKE_API_KEY_QUERY='{"query":"mutation($input: RevokeApiKeyInput!) { revokeApiKey(input: $input) { id name revokedAt } }","variables":{"input":{"id":"%s"}}}'
DELETE_INVITATION_QUERY='{"query":"mutation($appTokenId: String!) { deleteWorkspaceInvitation(appTokenId: $appTokenId) }","variables":{"appTokenId":"%s"}}'
BACKUP_CODE_STATUS_QUERY='{"query":"query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }"}'
DELETE_TFA_METHOD_QUERY='{"query":"mutation($twoFactorAuthenticationMethodId: UUID!) { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: $twoFactorAuthenticationMethodId) { success } }","variables":{"twoFactorAuthenticationMethodId":"%s"}}'
PROVISION_USER_QUERY='{"query":"mutation { initiateOTPProvisioningForAuthenticatedUser { uri } }"}'
# The three carriers of the dropped /auth/otp REST trio, in the reference's own arg and DTO shape
# (parity/metadata-stub-arms-2026-12-05/legs-reference-shapes.txt:14,24,30): verify takes a required
# otp and returns success + backupCodes, backup-codes takes a nullable otp, recovery takes a required
# userId plus a nullable otp.
VERIFY_OTP_QUERY='{"query":"mutation($otp: String!) { verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: $otp) { success backupCodes } }","variables":{"otp":"%s"}}'
OTP_BACKUP_CODES_QUERY='{"query":"mutation($otp: String) { generateTwoFactorAuthenticationBackupCodes(otp: $otp) { backupCodes } }","variables":{"otp":"%s"}}'
OTP_RECOVERY_QUERY='{"query":"mutation($userId: UUID!, $otp: String) { generateTwoFactorAuthenticationRecoveryCode(userId: $userId, otp: $otp) { recoveryCode expiresAt } }","variables":{"userId":"%s","otp":"%s"}}'

# Metadata carriers for the dropped REST /auth/workspace/activate and /auth/impersonate
# registrations. Each root reuses the same handler the REST route called, so the projected
# node carries the REST body's fields: activateWorkspace returns the workspace node with
# activationStatus, impersonate returns loginToken plus workspace.id.
ACTIVATE_WORKSPACE_QUERY='{"query":"mutation($data: ActivateWorkspaceInput!) { activateWorkspace(data: $data) { id displayName subdomain activationStatus } }","variables":{"data":{"displayName":"%s"}}}'
IMPERSONATE_QUERY='{"query":"mutation($userId: UUID!, $workspaceId: UUID!) { impersonate(userId: $userId, workspaceId: $workspaceId) { loginToken workspace { id } } }","variables":{"userId":"%s","workspaceId":"%s"}}'
IMPERSONATE_REFUSE_QUERY='{"query":"mutation($userId: UUID!, $workspaceId: UUID!) { impersonate(userId: $userId, workspaceId: $workspaceId) { __typename } }","variables":{"userId":"%s","workspaceId":"%s"}}'

md_activate_workspace() {
  meta_post "$(printf "$ACTIVATE_WORKSPACE_QUERY" "$1")" "${@:2}"
}

# $1 userId, $2 workspaceId, remaining args are curl headers.
md_impersonate() {
  meta_post "$(printf "$IMPERSONATE_QUERY" "$1" "$2")" "${@:3}"
}

md_impersonate_refuse() {
  meta_post "$(printf "$IMPERSONATE_REFUSE_QUERY" "$1" "$2")" "${@:3}"
}

md_reset_link() {
  meta_post "$(printf "$RESET_LINK_QUERY" "$1")"
}

md_validate_reset() {
  meta_post "$(printf "$VALIDATE_RESET_QUERY" "$1")"
}

md_update_password() {
  meta_post "$(printf "$UPDATE_PASSWORD_QUERY" "$1" "$2")"
}

md_resend_verification() {
  meta_post "$(printf "$RESEND_VERIFICATION_QUERY" "$1" "${2:-$BASE}")"
}

md_verify_email() {
  meta_post "$(printf "$VERIFY_EMAIL_QUERY" "$1" "$2" "${3:-$BASE}")"
}

md_check_user() {
  meta_post "$(printf "$CHECK_USER_QUERY" "$1")"
}

md_current_user() {
  meta_post "$CURRENT_USER_QUERY" "${@:1}"
}

md_current_workspace() {
  meta_post "$CURRENT_WORKSPACE_QUERY" "${@:1}"
}

md_sign_in() {
  meta_post "$(printf "$SIGN_IN_QUERY" "$1" "$2")"
}

md_exchange() {
  meta_post "$(printf "$EXCHANGE_QUERY" "$1" "${2:-$BASE}")"
}

# The metadata carrier of the dropped REST /auth/otp/provision route. The root takes the login token
# and the origin, resolves the workspace from the token, and answers the same otpauth uri the REST
# handler returned.
md_provision() {
  meta_post "$(printf "$PROVISION_QUERY" "$1" "${2:-$BASE}")"
}

# The metadata carrier of the dropped REST /auth/sign-up route. The response names the workspace and
# the token but not the user, so a leg that needs the founder id asks the token it was just given.
md_sign_up() {
  meta_post "$(printf "$SIGN_UP_QUERY" "$1" "$2")" "${@:3}"
}

md_signup_workspace() {
  printf '%s' "$BODY" \
    | grep -o '"availableWorkspacesForSignUp":\[{"id":"[^"]*"' | head -1 | cut -d'"' -f6
}

# The root mints a login token for the workspace it just founded (handlers.rs:issue_login_token), and
# that is the same credential the /auth/tokens exchange consumes, so a cookie leg needs no second
# round trip to establish its session.
md_signup_login_token() {
  printf '%s' "$BODY" \
    | grep -o '"availableWorkspacesForSignUp":\[{"id":"[^"]*","loginToken":"[^"]*"' | head -1 \
    | sed -n 's/.*"loginToken":"\([^"]*\)".*/\1/p'
}

md_current_user_id() {
  printf '%s' "$BODY" | grep -o '"currentUser":{"id":"[^"]*"' | head -1 | cut -d'"' -f6
}

# A workspace founded through the carrier takes the subdomain the server derives for it, which is
# built from the schema suffix rather than the workspace id, so a leg that needs a workspace-scoped
# origin has to read the value back instead of computing it.
md_current_workspace_subdomain() {
  printf '%s' "$BODY" | grep -o '"subdomain":"[^"]*"' | head -1 | cut -d'"' -f4
}

# The metadata carrier of the dropped REST /auth/login-token route. The root resolves the workspace
# from its origin argument, so the caller must pass the workspace's own subdomain origin.
md_get_login_token() {
  meta_post "$(printf "$LOGIN_TOKEN_QUERY" "$1" "$2" "$3")"
}

md_login_token_value() {
  printf '%s' "$BODY" | grep -o '"loginToken":{"token":"[^"]*"' | head -1 | cut -d'"' -f6
}

# The metadata carrier of the dropped REST /auth/roles route: the root answers the same rows the
# REST payload carried, and it is where an api-key guard failure surfaces as an error code.
md_get_roles() {
  meta_post "$GET_ROLES_QUERY" "${@:1}"
}

# The metadata carrier of the dropped REST /auth/workspace-invitations/resend route.
md_resend_invitation() {
  meta_post "$(printf "$RESEND_INVITATION_QUERY" "$1")" "${@:2}"
}

md_renew() {
  meta_post "$(printf "$RENEW_QUERY" "$1")"
}

md_sso_exchange() {
  meta_post "$(printf "$SSO_EXCHANGE_QUERY" "$1")"
}

md_otp_tokens() {
  meta_post "$(printf "$OTP_TOKENS_QUERY" "$1" "$2" "${3:-$BASE}")"
}

md_recovery_tokens() {
  meta_post "$(printf "$RECOVERY_TOKENS_QUERY" "$1" "$2" "${3:-$BASE}")"
}

md_sign_out() {
  meta_post "$(printf "$SIGN_OUT_QUERY" "$1")"
}

# The metadata carrier of the dropped REST /auth/api-keys route. The root resolves the workspace from
# the caller's own token and refuses an unresolvable roleId with the reference's not-found frame.
md_create_api_key() {
  meta_post "$(printf "$CREATE_API_KEY_QUERY" "$1" "$2" "$3")" "${@:4}"
}

# The metadata carrier of the dropped REST /auth/api-keys/token route. The root requires expiresAt, so
# the legs pass the key's own expiry, which is the lifetime the REST handler defaulted to.
md_api_key_token() {
  meta_post "$(printf "$API_KEY_TOKEN_QUERY" "$1" "$2")" "${@:3}"
}

# The metadata carrier of the dropped REST /auth/api-keys/revoke route. The root answers the api-key
# node directly rather than wrapped in an `apiKey` field the way the REST body did.
md_revoke_api_key() {
  meta_post "$(printf "$REVOKE_API_KEY_QUERY" "$1")" "${@:2}"
}

# The metadata carrier of the dropped REST /auth/workspace-invitations/delete route. The root answers
# the same bare "success"/"error" string the REST body carried.
md_delete_invitation() {
  meta_post "$(printf "$DELETE_INVITATION_QUERY" "$1")" "${@:2}"
}

# The metadata carrier of the dropped REST /auth/otp/backup-codes/status route.
md_backup_code_status() {
  meta_post "$BACKUP_CODE_STATUS_QUERY" "${@:1}"
}

# The metadata carrier of the dropped REST /auth/otp/method/delete route.
md_delete_tfa_method() {
  meta_post "$(printf "$DELETE_TFA_METHOD_QUERY" "$1")" "${@:2}"
}

# The metadata carrier of the dropped REST /auth/otp/provision-user route. The root takes no argument
# and reads the user off the credential, so the body is constant.
md_provision_user() {
  meta_post "$PROVISION_USER_QUERY" "$@"
}

# The metadata carrier of the dropped REST /auth/otp/verify route. The REST body carried
# twoFactorAuthenticationMethodId, which the reference's verify DTO does not have, so a caller that
# needs the id reads it from core.twoFactorAuthenticationMethod the way find_verified_method_id does.
md_verify_otp() {
  meta_post "$(printf "$VERIFY_OTP_QUERY" "$1")" "${@:2}"
}

# The metadata carrier of the dropped REST /auth/otp/backup-codes route.
md_otp_backup_codes() {
  meta_post "$(printf "$OTP_BACKUP_CODES_QUERY" "$1")" "${@:2}"
}

# The metadata carrier of the dropped REST /auth/otp/recovery/generate route.
md_otp_recovery_code() {
  meta_post "$(printf "$OTP_RECOVERY_QUERY" "$1" "$2")" "${@:3}"
}

error_sub_code() {
  printf '%s' "$BODY" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4
}

jwt_sub() {
  printf '%s' "$1" | cut -d. -f2 | tr '_-' '/+' | python3 -c \
    'import base64,json,sys; print(json.loads(base64.b64decode(sys.stdin.read() + "==")).get("sub", ""))'
}

extract() {
  printf '%s' "$BODY" | grep -o "\"$1\":\"[^\"]*\"" | head -1 | cut -d'"' -f4
}

error_code() {
  printf '%s' "$BODY" | grep -o '"error":"[^"]*"' | head -1 | cut -d'"' -f4
}

check() {
  local label="$1" expected="$2" actual="$3"

  if [ "$actual" = "$expected" ]; then
    printf 'PASS  %-34s HTTP %s\n' "$label" "$actual"
    results=$((results + 1))
  else
    printf 'FAIL  %-34s HTTP %s (expected %s)\n' "$label" "$actual" "$expected"
    failures=$((failures + 1))
  fi
}

check_value() {
  local label="$1" condition="$2"

  if [ "$condition" = "1" ]; then
    printf 'PASS  %-34s\n' "$label"
    results=$((results + 1))
  else
    printf 'FAIL  %-34s\n' "$label"
    failures=$((failures + 1))
  fi
}

printf 'health: %s\n\n' "$(curl -s "$BASE/healthz")"

md_sign_up "$EMAIL" "$PASSWORD"
check "sign up" 200 "$STATUS"
WORKSPACE_ID="$(md_signup_workspace)"
ACCESS_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
check_value "  workspace id present" "$([ -n "$WORKSPACE_ID" ] && echo 1 || echo 0)"
check_value "  access token present" "$([ -n "$ACCESS_TOKEN" ] && echo 1 || echo 0)"
check_value "  user workspace row created" "$([ "$(e2e_psql_tA "SELECT count(*) FROM core.\"userWorkspace\" WHERE \"workspaceId\" = '$WORKSPACE_ID'")" = 1 ] && echo 1 || echo 0)"
check_value "  admin role target created" "$([ "$(e2e_psql_tA "SELECT count(*) FROM core.\"roleTarget\" rt JOIN core.role r ON r.id = rt.\"roleId\" WHERE rt.\"workspaceId\" = '$WORKSPACE_ID' AND r.label = 'Admin'")" = 1 ] && echo 1 || echo 0)"
SIGNUP_SCHEMA="$(e2e_psql_tA "SELECT \"databaseSchema\" FROM core.workspace WHERE id = '$WORKSPACE_ID'")"
check_value "  workspace member row created" "$([ "$(e2e_psql_tA "SELECT count(*) FROM \"$SIGNUP_SCHEMA\".\"workspaceMember\" WHERE \"userEmail\" = '$EMAIL'")" = 1 ] && echo 1 || echo 0)"

md_check_user "$EMAIL"
check "check user exists" 200 "$STATUS"
check_value "  exists is true" "$(printf '%s' "$BODY" | grep -c '"exists":true')"

md_check_user "not-an-email"
check "check user with invalid email" 200 "$STATUS"
check_value "  invalid email is treated as new" "$(printf '%s' "$BODY" | grep -c '"exists":false')"

md_sign_up "$EMAIL" "$PASSWORD"
check "duplicate sign up rejected" 200 "$STATUS"
# The refusal survives the plane shift, only its carrier changes: REST put USER_ALREADY_EXISTS in the
# body's `error` field with status 403, the metadata plane answers 200 with the same token in
# extensions.subCode under a FORBIDDEN code.
check_value "  error subCode" "$([ "$(error_sub_code)" = "USER_ALREADY_EXISTS" ] && echo 1 || echo 0)"

md_current_user -H "authorization: Bearer $ACCESS_TOKEN"
check "me with access token" 200 "$STATUS"
check_value "  returns the user" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$EMAIL\"")"

md_current_user
check "me without token" 200 "$STATUS"
check_value "  unauthenticated without token" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_current_user -H "authorization: Bearer ${ACCESS_TOKEN}x"
check "me with tampered token" 200 "$STATUS"
check_value "  unauthenticated subCode" "$([ "$(error_sub_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_sign_in "$EMAIL" "WrongPass123"
check "login token wrong password" 200 "$STATUS"
check_value "  unauthenticated on wrong password" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_sign_in "$EMAIL" "$PASSWORD"
check "login token with right password" 200 "$STATUS"
LOGIN_TOKEN="$(md_login_token_for_workspace "$WORKSPACE_ID")"
check_value "  login token present" "$([ -n "$LOGIN_TOKEN" ] && echo 1 || echo 0)"

md_exchange "$LOGIN_TOKEN"
check "exchange login token" 200 "$STATUS"
REFRESH_TOKEN="$(md_token_field refreshToken)"
check_value "  refresh token present" "$([ -n "$REFRESH_TOKEN" ] && echo 1 || echo 0)"

md_exchange "$LOGIN_TOKEN"
check "login token is single use" 200 "$STATUS"
check_value "  replay rejected as unauthenticated" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_renew "$REFRESH_TOKEN"
check "renew refresh token" 200 "$STATUS"
NEW_REFRESH_TOKEN="$(md_token_field refreshToken)"
check_value "  new refresh token present" "$([ -n "$NEW_REFRESH_TOKEN" ] && echo 1 || echo 0)"

md_renew "$REFRESH_TOKEN"
check "rotated refresh token" 200 "$STATUS"
if [ "$EXPECT_ROTATED_REUSE" = "401" ]; then
  check_value "  rotated reuse rejected" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"
else
  check_value "  rotated reuse still answers" "$([ -n "$(md_token_field refreshToken)" ] && echo 1 || echo 0)"
fi

md_renew "$NEW_REFRESH_TOKEN"
check "new refresh token works" 200 "$STATUS"

md_sign_out "$NEW_REFRESH_TOKEN"
check "sign out" 200 "$STATUS"
check_value "  sign out reports true" "$(printf '%s' "$BODY" | grep -c '"signOut":true')"

md_renew "$NEW_REFRESH_TOKEN"
check "signed out token beyond grace" 200 "$STATUS"
if [ "$EXPECT_ROTATED_REUSE" = "401" ]; then
  check_value "  signed out token rejected" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"
else
  check_value "  signed out token still answers" "$([ -n "$(md_token_field refreshToken)" ] && echo 1 || echo 0)"
fi

HDRS="$(mktemp)"
COOKIE_EMAIL="cookies-$SUFFIX@nudge.test"
# metadata/api/handlers.rs:workspace_labels_from_origin reads a subdomain only from a first host
# label beginning with "ws-", so the origin argument of getLoginTokenFromCredentials has to carry
# the workspace's own subdomain rather than the 127.0.0.1 origin the cookie legs use. The subdomain
# itself is no longer requested at sign-up: the dropped REST route took it as an argument, the
# carrier's signUp does not, so the leg reads the server's own value back from
# currentUser.currentWorkspace.subdomain below.

post_cookie_flow() {
  local path="$1" body="$2"
  shift 2
  local response
  response="$(curl -s -D "$HDRS" -w $'\n%{http_code}' -X POST "$BASE$path" \
    -H 'content-type: application/json' -H "$SESSION_OPT_IN" "$@" -d "$body")"
  STATUS="${response##*$'\n'}"
  BODY="${response%$'\n'*}"
}

SESSION_OPT_IN="x-twenty-session-cookie: 1"

# The dropped REST /auth/sign-up was the suite's only entry point that founded an account AND handed
# out the opt-in session cookie, so the session is established the way a returning user establishes
# it: the carrier founds the account, and the still-mounted /auth/tokens exchange issues the cookie
# for its login token. Measured on a lane server: the exchange sets twenty-session with no cookie
# presented, and that cookie then serves currentUser.
md_sign_up "$COOKIE_EMAIL" "$PASSWORD"
check "cookie sign up" 200 "$STATUS"
COOKIE_WORKSPACE="$(md_signup_workspace)"
COOKIE_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
# Read off the sign-up response before the next request replaces $BODY: the login token only exists
# in the frame the carrier root answered, so extracting it later silently yields an empty credential
# and every cookie leg below fails on the exchange instead of naming this one.
COOKIE_LOGIN_TOKEN="$(md_signup_login_token)"
check_value "  carrier named a login token" "$([ -n "$COOKIE_LOGIN_TOKEN" ] && echo 1 || echo 0)"
md_current_user -H "authorization: Bearer $COOKIE_TOKEN"
COOKIE_SUBDOMAIN="$(md_current_workspace_subdomain)"
COOKIE_WS_ORIGIN="http://$COOKIE_SUBDOMAIN.localhost:${BASE##*:}"
check_value "  cookie workspace origin resolved" "$([ -n "$COOKIE_SUBDOMAIN" ] && echo 1 || echo 0)"

post_cookie_flow /auth/tokens "{\"loginToken\":\"$COOKIE_LOGIN_TOKEN\",\"workspaceId\":\"$COOKIE_WORKSPACE\"}" \
  -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "cookie session established" 200 "$STATUS"
SESSION_COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
check_value "  session cookie issued" "$([ -n "$SESSION_COOKIE" ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "me with session cookie" 200 "$STATUS"
check_value "  returns the cookie user" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$COOKIE_EMAIL\"")"

md_current_user -H "cookie: twenty-session=$SESSION_COOKIE"
check "me with cookie without opt-in" 200 "$STATUS"
check_value "  unauthenticated without opt-in" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_current_user -H "authorization: Bearer $SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "session token as bearer rejected" 200 "$STATUS"
check_value "  cookie-only message" "$(printf '%s' "$BODY" | grep -c 'only accepted from the session cookie')"

post_cookie_flow /auth/token "{\"refreshToken\":\"garbage\"}" -H "cookie: twenty-session=$SESSION_COOKIE" \
  -H "$SESSION_OPT_IN" -H "origin: http://evil.example"
check "csrf foreign origin blocked" 403 "$STATUS"
check_value "  csrf error code" "$([ "$(error_code)" = "CSRF_ORIGIN_MISMATCH" ] && echo 1 || echo 0)"

post_cookie_flow /auth/token "{\"refreshToken\":\"garbage\"}" -H "cookie: twenty-session=$SESSION_COOKIE" \
  -H "$SESSION_OPT_IN"
check "csrf missing origin fails closed" 403 "$STATUS"

md_current_workspace -H "cookie: twenty-session=$SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
COOKIE_WORKSPACE_ID="$(printf '%s' "$BODY" | grep -o '"currentWorkspace":{"id":"[^"]*"' | cut -d'"' -f6)"
check_value "  workspace id via the metadata plane" "$([ -n "$COOKIE_WORKSPACE_ID" ] && echo 1 || echo 0)"

md_get_login_token "$COOKIE_EMAIL" "$PASSWORD" "$COOKIE_WS_ORIGIN"
check "login token on the metadata plane" 200 "$STATUS"
COOKIE_LOGIN_TOKEN="$(md_login_token_value)"
check_value "  getLoginTokenFromCredentials carries the login token" "$([ -n "$COOKIE_LOGIN_TOKEN" ] && echo 1 || echo 0)"
check_value "  the token is dated" "$([ "$(printf '%s' "$BODY" | grep -c '"expiresAt":"')" -ge 1 ] && echo 1 || echo 0)"

post_cookie_flow /auth/tokens "{\"loginToken\":\"$COOKIE_LOGIN_TOKEN\",\"workspaceId\":\"$COOKIE_WORKSPACE_ID\"}" \
  -H "cookie: twenty-session=$SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: http://127.0.0.1:3000"
check "exchange with allowed origin" 200 "$STATUS"
NEW_SESSION_COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
check_value "  replacement cookie issued" "$([ -n "$NEW_SESSION_COOKIE" ] && echo 1 || echo 0)"
check_value "  replacement differs" "$([ "$NEW_SESSION_COOKIE" != "$SESSION_COOKIE" ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "old session superseded" 200 "$STATUS"
# The refusal is carried, not its HTTP status: REST answered 401 SESSION_SUPERSEDED, the metadata
# plane puts the same reason in extensions.subCode under an INTERNAL_SERVER_ERROR code.
check_value "  superseded session refused" "$(printf '%s' "$BODY" | grep -c 'Session was replaced by a newer sign-in.')"
check_value "  supersede reason named" "$([ "$(error_sub_code)" = "SESSION_SUPERSEDED" ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "replacement session works" 200 "$STATUS"
check_value "  replacement cookie serves the user" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$COOKIE_EMAIL\"")"

md_get_login_token "$COOKIE_EMAIL" "$PASSWORD" "$COOKIE_WS_ORIGIN"
check "login token for bridge flow" 200 "$STATUS"
COOKIE_LOGIN_TOKEN="$(md_login_token_value)"

post_cookie_flow /auth/tokens "{\"loginToken\":\"$COOKIE_LOGIN_TOKEN\",\"workspaceId\":\"$COOKIE_WORKSPACE_ID\"}" \
  -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" \
  -H "origin: http://127.0.0.1:3000"
check "bridge exchange" 200 "$STATUS"
COOKIE_REFRESH_TOKEN="$(extract refreshToken)"
NEW_SESSION_COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
check_value "  bridge cookie captured" "$([ -n "$NEW_SESSION_COOKIE" ] && echo 1 || echo 0)"

post_cookie_flow /auth/token "{\"refreshToken\":\"$COOKIE_REFRESH_TOKEN\"}" \
  -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" \
  -H "origin: http://127.0.0.1:3000"
check "renewal with presented session" 200 "$STATUS"
check_value "  bridge reuses the session" "$([ -z "$(grep -o 'twenty-session=sess_' "$HDRS" | head -1)" ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "reused session still active" 200 "$STATUS"
check_value "  bridge session still serves the user" "$(printf '%s' "$BODY" | grep -c "\"email\":\"$COOKIE_EMAIL\"")"

post_cookie_flow /auth/sign-out "{}" -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" \
  -H "origin: http://127.0.0.1:3000"
check "cookie sign out" 200 "$STATUS"
check_value "  cookie cleared" "$([ "$(grep -c 'Expires=Thu, 01 Jan 1970 00:00:00 GMT' "$HDRS")" -ge 1 ] && echo 1 || echo 0)"

md_current_user -H "cookie: twenty-session=$NEW_SESSION_COOKIE" -H "$SESSION_OPT_IN" -H "origin: $BASE"
check "signed out session rejected" 200 "$STATUS"
check_value "  signed out session unauthenticated" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

rm -f "$HDRS"

for section in "$(dirname "$0")"/e2e/*.inc.sh; do
  [ -f "$section" ] && source "$section"
done

plus_one_year="$(date -u -v+1y "+%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || date -u -d "+1 year" "+%Y-%m-%dT%H:%M:%SZ")"

md_get_roles -H "authorization: Bearer $ACCESS_TOKEN"
check "roles listed" 200 "$STATUS"
check_value "  roles listed without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
ADMIN_ROLE_ID="$(printf '%s' "$BODY" | grep -o '{"id":"[^"]*","label":"Admin"' | cut -d'"' -f4)"
check_value "  admin role found" "$([ -n "$ADMIN_ROLE_ID" ] && echo 1 || echo 0)"

md_create_api_key "e2e key" "$plus_one_year" "$ADMIN_ROLE_ID" \
  -H "authorization: Bearer $ACCESS_TOKEN"
check "api key created" 200 "$STATUS"
check_value "  create answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
API_KEY_ID="$(printf '%s' "$BODY" | grep -o '"createApiKey":{[^}]*}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
check_value "  key id present" "$([ -n "$API_KEY_ID" ] && echo 1 || echo 0)"

md_api_key_token "$API_KEY_ID" "$plus_one_year" -H "authorization: Bearer $ACCESS_TOKEN"
check "api key token minted" 200 "$STATUS"
API_KEY_TOKEN="$(md_token_field generateApiKeyToken)"
check_value "  token present" "$([ -n "$API_KEY_TOKEN" ] && echo 1 || echo 0)"

md_current_user -H "authorization: Bearer $API_KEY_TOKEN"
check "me rejects api key context" 200 "$STATUS"
check_value "  unauthenticated for api key" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

md_get_roles -H "authorization: Bearer $API_KEY_TOKEN"
check "roles with api key token" 200 "$STATUS"
check_value "  api key reads role rows" "$(printf '%s' "$BODY" | grep -c '"getRoles":\[')"

md_revoke_api_key "$API_KEY_ID" -H "authorization: Bearer $ACCESS_TOKEN"
check "api key revoked" 200 "$STATUS"
check_value "  revokedAt set" "$(printf '%s' "$BODY" | grep -c '"revokedAt":"[0-9]')"

md_get_roles -H "authorization: Bearer $API_KEY_TOKEN"
check_value "  revoked api key rejected" "$([ "$(graphql_error_code)" = "FORBIDDEN" ] && echo 1 || echo 0)"
check_value "  revoked message" "$(printf '%s' "$BODY" | grep -c 'This API Key is revoked')"

md_create_api_key "expired key" "2020-01-01T00:00:00Z" "$ADMIN_ROLE_ID" \
  -H "authorization: Bearer $ACCESS_TOKEN"
check "expired key created" 200 "$STATUS"
check_value "  expired key answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
EXPIRED_KEY_ID="$(printf '%s' "$BODY" | grep -o '"createApiKey":{[^}]*}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
check_value "  expired key id present" "$([ -n "$EXPIRED_KEY_ID" ] && echo 1 || echo 0)"

md_api_key_token "$EXPIRED_KEY_ID" "$plus_one_year" -H "authorization: Bearer $ACCESS_TOKEN"
check "minting for expired key rejected" 200 "$STATUS"
check_value "  mint refusal frame" "$([ "$(graphql_error_code)" = "INTERNAL_SERVER_ERROR" ] && echo 1 || echo 0)"
check_value "  mint refused the expired key" "$([ "$(error_sub_code)" = "API_KEY_EXPIRED" ] && echo 1 || echo 0)"
check_value "  expired message" "$(printf '%s' "$BODY" | grep -c 'This API Key has expired')"

in_two_seconds="$(date -u -v+2S "+%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || date -u -d "+2 seconds" "+%Y-%m-%dT%H:%M:%SZ")"
md_create_api_key "short lived key" "$in_two_seconds" "$ADMIN_ROLE_ID" \
  -H "authorization: Bearer $ACCESS_TOKEN"
check "short lived key created" 200 "$STATUS"
check_value "  short lived key answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
SHORT_KEY_ID="$(printf '%s' "$BODY" | grep -o '"createApiKey":{[^}]*}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
check_value "  short lived key id present" "$([ -n "$SHORT_KEY_ID" ] && echo 1 || echo 0)"

# The token has to outlive the sleep so the constraint that actually fires below is the key row's
# expiry (api_keys.rs:111, forbidden "This API Key is expired"). Minted with the key's own two-second
# expiry instead, the JWT's own exp elapses at the same instant and the rejection is the signature
# layer's unauthenticated one, which is not what this leg claims to observe. Minting while the key is
# still live is what validate_api_key_for_minting requires, and it is: creation is milliseconds earlier.
md_api_key_token "$SHORT_KEY_ID" "$plus_one_year" -H "authorization: Bearer $ACCESS_TOKEN"
check "short lived token minted" 200 "$STATUS"
SHORT_TOKEN="$(md_token_field generateApiKeyToken)"
check_value "  short lived token present" "$([ -n "$SHORT_TOKEN" ] && echo 1 || echo 0)"

md_get_roles -H "authorization: Bearer $SHORT_TOKEN"
check "short lived token works" 200 "$STATUS"
check_value "  short lived key reads role rows" "$(printf '%s' "$BODY" | grep -c '"getRoles":\[')"

sleep 3

md_get_roles -H "authorization: Bearer $SHORT_TOKEN"
check_value "  expired api key rejected" "$([ "$(graphql_error_code)" = "FORBIDDEN" ] && echo 1 || echo 0)"
check_value "  expired message" "$(printf '%s' "$BODY" | grep -c 'This API Key is expired')"

md_create_api_key "bad role key" "$plus_one_year" "$(uuidgen)" \
  -H "authorization: Bearer $ACCESS_TOKEN"
check "api key with unknown role rejected" 200 "$STATUS"
check_value "  unknown role code" "$([ "$(graphql_error_code)" = "NOT_FOUND" ] && echo 1 || echo 0)"
check_value "  unknown role frame" "$(printf '%s' "$BODY" | grep -c 'Could not find flat entity in maps')"

md_create_api_key "e2e key" "$plus_one_year" "$ADMIN_ROLE_ID"
check "api key creation needs auth" 200 "$STATUS"
check_value "  unauthenticated without a token" "$([ "$(graphql_error_code)" = "UNAUTHENTICATED" ] && echo 1 || echo 0)"

printf '\n%d checks, %d failures\n' "$results" "$failures"

[ "$failures" = "0" ]
