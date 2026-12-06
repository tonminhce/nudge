EMAIL="2fa-$SUFFIX@nudge.test"
TFA_PASSWORD="SuperSecret123"

totp_code_at() {
  node -e '
    const [secret, offsetSteps] = process.argv.slice(1);
    const crypto = require("node:crypto");
    const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let bits = 0;
    let value = 0;
    const bytes = [];
    for (const ch of secret) {
      const index = alphabet.indexOf(ch.toUpperCase());
      if (index < 0) process.exit(1);
      value = (value << 5) | index;
      bits += 5;
      if (bits >= 8) {
        bytes.push((value >>> (bits - 8)) & 0xff);
        bits -= 8;
      }
    }
    const counter = Math.floor(Date.now() / 1000 / 30) - Number(offsetSteps || 0);
    const counterBuffer = Buffer.alloc(8);
    counterBuffer.writeBigUInt64BE(BigInt(counter));
    const digest = crypto.createHmac("sha1", Buffer.from(bytes)).update(counterBuffer).digest();
    const offset = digest[digest.length - 1] & 0xf;
    const binary =
      ((digest[offset] & 0x7f) << 24) |
      ((digest[offset + 1] & 0xff) << 16) |
      ((digest[offset + 2] & 0xff) << 8) |
      (digest[offset + 3] & 0xff);
    process.stdout.write(String(binary % 1000000).padStart(6, "0"));
  ' "$1" "${2:-0}"
}

CODE_PATTERN='[0-9A-Z]\{5\}-[0-9A-Z]\{5\}-[0-9A-Z]\{5\}-[0-9A-Z]\{5\}'

md_sign_up "$EMAIL" "$TFA_PASSWORD"
check "2fa sign up" 200 "$STATUS"
TFA_WORKSPACE="$(md_signup_workspace)"
# The carrier signUp response names the workspace but not the user, so the founder id is read back
# from the token the root just returned.
TFA_ACCESS_TOKEN="$(md_token_field accessOrWorkspaceAgnosticToken)"
md_current_user -H "authorization: Bearer $TFA_ACCESS_TOKEN"
TFA_USER_ID="$(md_current_user_id)"
check_value "  workspace present" "$([ -n "$TFA_WORKSPACE" ] && echo 1 || echo 0)"
check_value "  user id present" "$([ -n "$TFA_USER_ID" ] && echo 1 || echo 0)"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
check "2fa login token" 200 "$STATUS"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"

md_provision "$TFA_LOGIN_TOKEN"
check "otp provision" 200 "$STATUS"
TFA_URI="$(extract uri)"
TFA_SECRET="$(printf '%s' "$TFA_URI" | sed -n 's/.*secret=\([A-Za-z2-7]*\).*/\1/p')"
check_value "  otpauth uri present" "$([ -n "$TFA_URI" ] && echo 1 || echo 0)"
check_value "  uri carries totp params" "$(printf '%s' "$TFA_URI" | grep -c 'algorithm=SHA1&issuer=')"
check_value "  secret extracted" "$([ ${#TFA_SECRET} -eq 16 ] && echo 1 || echo 0)"

md_provision "$TFA_LOGIN_TOKEN"
check "otp provision reuses pending secret" 200 "$STATUS"
check_value "  same uri" "$([ "$(extract uri)" = "$TFA_URI" ] && echo 1 || echo 0)"

md_exchange "$TFA_LOGIN_TOKEN"
check "sign in while only pending" 200 "$STATUS"
TFA_ACCESS="$(md_token_field accessOrWorkspaceAgnosticToken)"
check_value "  access token present" "$([ -n "$TFA_ACCESS" ] && echo 1 || echo 0)"

TFA_OTP="$(totp_code_at "$TFA_SECRET" 0)"
md_verify_otp "$TFA_OTP" -H "authorization: Bearer $TFA_ACCESS"
check "otp verify enrolls" 200 "$STATUS"
check_value "  verify answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
# The reference's verify DTO is {success, backupCodes} and carries no method id, so the id the next
# legs need comes from the same row find_verified_method_id selects.
TFA_METHOD_ID="$(e2e_psql_tA "SELECT m.id FROM core.\"twoFactorAuthenticationMethod\" m JOIN core.\"userWorkspace\" uw ON uw.id = m.\"userWorkspaceId\" WHERE m.\"workspaceId\" = '$TFA_WORKSPACE' AND m.status = 'VERIFIED' AND m.\"deletedAt\" IS NULL AND uw.\"userId\" = '$TFA_USER_ID' LIMIT 1" | tr -d '[:space:]')"
BACKUP_CODES="$(printf '%s' "$BODY" | grep -o '"backupCodes":\[[^]]*\]')"
FIRST_BACKUP_CODE="$(printf '%s' "$BACKUP_CODES" | grep -o "\"$CODE_PATTERN\"" | head -1 | tr -d '"')"
SECOND_BACKUP_CODE="$(printf '%s' "$BACKUP_CODES" | grep -o "\"$CODE_PATTERN\"" | sed -n 2p | tr -d '"')"
check_value "  method id present" "$([ -n "$TFA_METHOD_ID" ] && echo 1 || echo 0)"
check_value "  ten backup codes" "$(printf '%s' "$BACKUP_CODES" | grep -o "\"$CODE_PATTERN\"" | wc -l | awk '{print ($1 == 10) ? 1 : 0}')"

md_backup_code_status -H "authorization: Bearer $TFA_ACCESS"
check "backup code status" 200 "$STATUS"
check_value "  ten remaining" "$(printf '%s' "$BODY" | grep -c '"remainingBackupCodeCount":10')"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
check "login token after enrollment" 200 "$STATUS"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"

md_exchange "$TFA_LOGIN_TOKEN"
check "exchange requires otp" 200 "$STATUS"
check_value "  no token issued while unverified" "$([ -z "$(md_token_field accessOrWorkspaceAgnosticToken)" ] && echo 1 || echo 0)"
check_value "  verification required code" "$([ "$(error_sub_code)" = "TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED" ] && echo 1 || echo 0)"

FUTURE_OTP="$(totp_code_at "$TFA_SECRET" 3)"
md_otp_tokens "$TFA_LOGIN_TOKEN" "$FUTURE_OTP"
check "wrong otp rejected" 200 "$STATUS"
check_value "  invalid otp code" "$([ "$(error_sub_code)" = "INVALID_OTP" ] && echo 1 || echo 0)"
check_value "  no token issued for a wrong otp" "$([ -z "$(md_token_field accessOrWorkspaceAgnosticToken)" ] && echo 1 || echo 0)"
check_value "  login token survives failed otp" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"

md_otp_tokens "$TFA_LOGIN_TOKEN" "$FUTURE_OTP"
check "second wrong otp still invalid not throttled" 200 "$STATUS"
check_value "  still an invalid otp rather than a throttle" "$([ "$(error_sub_code)" = "INVALID_OTP" ] && echo 1 || echo 0)"

TFA_OTP="$(totp_code_at "$TFA_SECRET" -1)"
md_otp_tokens "$TFA_LOGIN_TOKEN" "$TFA_OTP"
check "next step otp issues tokens" 200 "$STATUS"
check_value "  access token issued" "$([ -n "$(md_token_field accessOrWorkspaceAgnosticToken)" ] && echo 1 || echo 0)"

md_otp_tokens "$TFA_LOGIN_TOKEN" "$TFA_OTP"
check "otp replay rejected" 200 "$STATUS"
check_value "  replay is invalid otp" "$([ "$(error_sub_code)" = "INVALID_OTP" ] && echo 1 || echo 0)"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"
md_recovery_tokens "$TFA_LOGIN_TOKEN" "$FIRST_BACKUP_CODE"
check "backup code redeems login" 200 "$STATUS"
RECOVERY_ACCESS="$(md_token_field accessOrWorkspaceAgnosticToken)"
check_value "  tokens from backup code" "$([ -n "$RECOVERY_ACCESS" ] && echo 1 || echo 0)"
check_value "  no provisioning uri" "$(printf '%s' "$BODY" | grep -c '"provisioningUri":null')"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"
md_recovery_tokens "$TFA_LOGIN_TOKEN" "$FIRST_BACKUP_CODE"
check "backup code works exactly once" 200 "$STATUS"
check_value "  invalid recovery code" "$([ "$(error_sub_code)" = "INVALID_RECOVERY_CODE" ] && echo 1 || echo 0)"
check_value "  no token issued for a spent code" "$([ -z "$(md_token_field accessOrWorkspaceAgnosticToken)" ] && echo 1 || echo 0)"

TFA_OTP="$(totp_code_at "$TFA_SECRET" 0)"
md_otp_recovery_code "$TFA_USER_ID" "$TFA_OTP" -H "authorization: Bearer $RECOVERY_ACCESS"
check "recovery code for self rejected" 200 "$STATUS"
# The refusal survives the plane shift, only its carrier changes: REST answered 403 with the code in
# the body's error cell, the metadata plane answers 200 with the same refusal text. The
# RECOVERY_CODE_TARGET_NOT_ALLOWED token itself is lost by the carrier's error mapping, so the leg
# names the message rather than the flattened INTERNAL_SERVER_ERROR code.
check_value "  self-target refusal" "$(printf '%s' "$BODY" | grep -c 'recovery code cannot be generated for yourself')"

sleep $(( 61 - $(date +%s) % 30 ))
TFA_OTP="$(totp_code_at "$TFA_SECRET" 0)"
md_otp_backup_codes "$TFA_OTP" -H "authorization: Bearer $RECOVERY_ACCESS"
check "backup codes regenerated" 200 "$STATUS"
check_value "  regeneration answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
NEW_FIRST_CODE="$(printf '%s' "$BODY" | grep -o "\"$CODE_PATTERN\"" | head -1 | tr -d '"')"
check_value "  fresh code differs" "$([ -n "$NEW_FIRST_CODE" ] && [ "$NEW_FIRST_CODE" != "$FIRST_BACKUP_CODE" ] && echo 1 || echo 0)"

md_backup_code_status -H "authorization: Bearer $RECOVERY_ACCESS"
check_value "  fresh set counts ten" "$(printf '%s' "$BODY" | grep -c '"remainingBackupCodeCount":10')"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"
md_recovery_tokens "$TFA_LOGIN_TOKEN" "$SECOND_BACKUP_CODE"
check "revoked old code rejected" 200 "$STATUS"
check_value "  revoked code refusal" "$([ "$(error_sub_code)" = "INVALID_RECOVERY_CODE" ] && echo 1 || echo 0)"

md_recovery_tokens "$TFA_LOGIN_TOKEN" "totally-wrong-code"
check "garbage recovery code rejected" 200 "$STATUS"
check_value "  invalid recovery code" "$([ "$(error_sub_code)" = "INVALID_RECOVERY_CODE" ] && echo 1 || echo 0)"

md_delete_tfa_method "$TFA_METHOD_ID" -H "authorization: Bearer $RECOVERY_ACCESS"
check "2fa method disabled" 200 "$STATUS"
check_value "  success true" "$(printf '%s' "$BODY" | grep -c '"success":true')"

md_backup_code_status -H "authorization: Bearer $RECOVERY_ACCESS"
check_value "  backup codes gone" "$(printf '%s' "$BODY" | grep -c '"remainingBackupCodeCount":0')"

md_sign_in "$EMAIL" "$TFA_PASSWORD"
TFA_LOGIN_TOKEN="$(md_login_token_for_workspace "$TFA_WORKSPACE")"
check_value "  login token minted" "$([ -n "$TFA_LOGIN_TOKEN" ] && echo 1 || echo 0)"
md_exchange "$TFA_LOGIN_TOKEN"
check "exchange works after disable" 200 "$STATUS"
TFA_ACCESS="$(md_token_field accessOrWorkspaceAgnosticToken)"

md_verify_otp "000000" -H "authorization: Bearer $RECOVERY_ACCESS"
check "verify without method rejected" 200 "$STATUS"
# Same plane shift as the self-target leg above: REST answered 403 with INVALID_CONFIGURATION in the
# body's error cell; the carrier's mapping flattens that token, so the leg pins the refusal text the
# method lookup produces.
check_value "  method-not-found refusal" "$(printf '%s' "$BODY" | grep -c 'Two Factor Authentication Method not found')"

md_provision_user -H "authorization: Bearer $TFA_ACCESS"
check "authenticated provisioning" 200 "$STATUS"
check_value "  provisioning answered without error" "$([ -z "$(graphql_error_code)" ] && echo 1 || echo 0)"
check_value "  uri present" "$(printf '%s' "$BODY" | grep -c '"uri":"otpauth://totp/')"
