import json
import os
import re
import subprocess

ENV_PATH = "/tmp/nudge-server.env"
OUT_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "port-db-schema.json")

COLUMN_SQL = """
SELECT ordinal_position, column_name, data_type, is_nullable,
       coalesce(column_default, '') AS column_default
FROM information_schema.columns
WHERE table_schema = 'core' AND table_name = 'skill'
ORDER BY ordinal_position
"""

INDEX_SQL = """
SELECT indexname, indexdef FROM pg_indexes
WHERE schemaname = 'core' AND tablename = 'skill'
ORDER BY indexname
"""

COUNT_SQL = 'SELECT count(*) FROM core."skill"'


def database_url():
    with open(ENV_PATH, encoding="utf-8") as handle:
        for line in handle:
            if line.strip().startswith("PG_DATABASE_URL="):
                return line.strip().split("=", 1)[1]
    raise SystemExit("PG_DATABASE_URL is not present in the port env file")


def psql(url, sql):
    env = dict(os.environ)
    env["PGPASSWORD"] = re.match(r"postgres(?:ql)?://[^@]*:([^@]*)@", url).group(1)
    host, port, database = re.match(
        r"postgres(?:ql)?://[^@]*@([^:/]+):(\d+)/([^?]+)", url
    ).groups()
    result = subprocess.run(
        [
            "psql",
            "-X",
            "-A",
            "-t",
            "-F",
            "|",
            "-h",
            host,
            "-p",
            port,
            "-U",
            re.match(r"postgres(?:ql)?://([^:]*):", url).group(1),
            "-d",
            database,
            "-c",
            sql,
        ],
        capture_output=True,
        text=True,
        env=env,
        check=True,
    )
    return [line for line in result.stdout.splitlines() if line.strip()]


def main():
    url = database_url()

    columns = []
    for line in psql(url, COLUMN_SQL):
        ordinal, name, data_type, nullable, default = line.split("|")
        columns.append(
            {
                "ordinal": int(ordinal),
                "column": name,
                "dataType": data_type,
                "nullable": nullable,
                "default": default,
            }
        )

    indexes = []
    for line in psql(url, INDEX_SQL):
        name, definition = line.split("|", 1)
        indexes.append({"index": name, "definition": definition})

    row_count = int(psql(url, COUNT_SQL)[0])

    payload = {
        "columns": columns,
        "indexes": indexes,
        "rowCount": row_count,
        "readOnly": True,
        "source": "port parity database on 127.0.0.1:5444, schema core, table skill",
        "note": "captured with SELECT-only statements; the port server binary is not restarted by this script",
    }

    with open(OUT_PATH, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=1, sort_keys=True)
        handle.write("\n")

    print("columns", len(columns), "indexes", len(indexes), "rowCount", row_count)


if __name__ == "__main__":
    main()
