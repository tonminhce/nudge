import json
import subprocess
import urllib.request

ROOT = "http://127.0.0.1:3001/metadata"
WS_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
CREDS = "/tmp/nudge-ref-creds.json"

SIGN_IN = """
mutation SignIn($email: String!, $password: String!) {
  signIn(email: $email, password: $password) {
    availableWorkspaces { availableWorkspacesForSignIn { id displayName loginToken } }
    tokens { accessOrWorkspaceAgnosticToken { token expiresAt } }
  }
}
"""

EXCHANGE = """
mutation Exchange($loginToken: String!, $origin: String!) {
  getAuthTokensFromLoginToken(loginToken: $loginToken, origin: $origin) {
    tokens { accessOrWorkspaceAgnosticToken { token expiresAt } }
  }
}
"""

MCP_SERVER = """
query McpServer($id: UUID!) {
  mcpServer(id: $id) { id label url isActive }
}
"""

SCHEMA = """
query Schema {
  __schema {
    mutationType { fields { name } }
    queryType { fields { name } }
  }
}
"""


def gql(query, variables=None, token=None):
    payload = json.dumps({"query": query, "variables": variables or {}}).encode()
    request = urllib.request.Request(ROOT, data=payload, method="POST")
    request.add_header("content-type", "application/json")
    if token:
        request.add_header("authorization", f"Bearer {token}")
    with urllib.request.urlopen(request, timeout=40) as response:
        return json.loads(response.read().decode())


def sql(statement):
    result = subprocess.run(
        ["docker", "exec", "-i", "twenty-ref", "sh", "-lc", 'psql "$PG_DATABASE_URL" -At'],
        input=statement,
        capture_output=True,
        text=True,
        timeout=120,
    )
    if result.returncode != 0:
        raise SystemExit(result.stderr.strip())
    return [line for line in result.stdout.split("\n") if line.strip()]


creds = json.load(open(CREDS))
signed_in = gql(SIGN_IN, {"email": creds["email"], "password": creds["password"]})
workspace = signed_in["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]
exchanged = gql(
    EXCHANGE, {"loginToken": workspace["loginToken"], "origin": creds["origin"]}
)
token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"][
    "token"
]

schema = gql(SCHEMA, token=token)["data"]["__schema"]
mutations = [field["name"] for field in schema["mutationType"]["fields"]]
queries = [field["name"] for field in schema["queryType"]["fields"]]

capture = {
    "reference": {
        "origin": "http://127.0.0.1:3001",
        "workspaceOrigin": f"http://{WS_HOST}",
        "workspaceId": workspace["id"],
        "workspaceDisplayName": workspace.get("displayName"),
        "readOnly": True,
    },
    "wire": {
        "mcpServerQuery": gql(
            MCP_SERVER,
            {"id": "00000000-0000-0000-0000-000000000000"},
            token,
        ),
        "mcpOperations": {
            "queries": sorted(name for name in queries if "mcp" in name.lower()),
            "mutations": sorted(name for name in mutations if "mcp" in name.lower()),
        },
        "workflowOperations": {
            "queries": sorted(name for name in queries if "workflow" in name.lower()),
            "mutations": sorted(name for name in mutations if "workflow" in name.lower()),
        },
    },
    "database": {
        "featureFlagRowsForTheFlag": sql(
            "SELECT count(*) FROM core.\"featureFlag\" WHERE key = 'IS_MCP_SERVERS_ENABLED';"
        ),
        "featureFlagRowsForTheWorkspace": sql(
            "SELECT count(*) FROM core.\"featureFlag\" "
            f"WHERE \"workspaceId\" = '{workspace['id']}';"
        ),
        "featureFlagTableLocations": sql(
            "SELECT table_schema || '.' || table_name FROM information_schema.tables "
            "WHERE table_name ILIKE '%featureflag%';"
        ),
        "mcpServerRows": sql("SELECT count(*) FROM core.\"mcpServer\";"),
        "workspaceCount": sql("SELECT count(*) FROM core.workspace;"),
    },
}

print(json.dumps(capture, indent=2))
