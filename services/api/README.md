# StorByte API

An optional Phase-1 control-plane scaffold for StorByte. It does **not** proxy
Google Drive file bytes: file reads and streaming belong to the desktop app.
Health reporting and device management are implemented; the auth, user and
licence endpoints below deliberately return `501 Not Implemented`.

## Run locally

Install Go 1.22 or newer. From the repository root, start PostgreSQL with Docker
Compose, then run the Go process separately (Compose does not start the API):

```sh
docker compose up -d postgres
cd services/api
cp .env.example .env
go run ./cmd/server
```

On PowerShell, use `Copy-Item .env.example .env` for the copy step. The defaults
match the local PostgreSQL service in the root `docker-compose.yml`. Existing
values in the process environment take precedence over `.env`.

The server attempts to connect to PostgreSQL and apply the SQL migrations on
startup. A connection failure is logged and the API still starts with degraded
health; migration failures are logged as warnings. Stop the process with Ctrl+C.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `STORBYTE_API_ADDR` | `:8080` | HTTP listen address |
| `DATABASE_URL` | `postgres://storbyte:storbyte@localhost:5432/storbyte?sslmode=disable` | Local prototype PostgreSQL connection |
| `STORBYTE_DEV_AUTH_TOKEN` | unset | Placeholder bearer token for the device routes, local development only |
| `STORBYTE_DEV_AUTH_USER_ID` | unset | UUID of the `users` row that the placeholder token authenticates as |
| `STROEX_MIGRATIONS_DIR` | Auto-detected `migrations` directory | Optional SQL migration-directory override; the Go helper currently retains this legacy variable name |

## Registered routes

| Method | Route | Phase-1 status |
| --- | --- | --- |
| GET | `/health` | Implemented; HTTP 200 with database connectivity information |
| POST | `/auth/register` | Stub; HTTP 501 |
| POST | `/auth/login` | Stub; HTTP 501 |
| GET | `/user` | Stub; HTTP 501 |
| GET | `/devices` | Implemented; requires authentication |
| POST | `/devices` | Implemented; requires authentication |
| DELETE | `/devices/{id}` | Implemented; requires authentication |
| GET | `/license` | Stub; HTTP 501 |
| POST | `/license/activate` | Stub; HTTP 501 |

For example, `curl http://localhost:8080/health` returns JSON shaped like:

```json
{
  "status": "ok",
  "service": "storbyte-api",
  "time": "2026-01-01T00:00:00Z",
  "database": true,
  "fileProxy": false
}
```

The timestamp is generated for each request in UTC. A missing pool or failed
database ping changes `status` to `"degraded"` and `database` to `false`, while
HTTP status remains **200** and `fileProxy` stays **false**. Consumers that need
database readiness must inspect those JSON fields; this is not a schema or
migration-readiness check.

Every stub returns `{"error":"not implemented in Phase 1 prototype scaffold"}`.
It does not authenticate a user, register a device or activate a licence.

## Devices

These routes manage device metadata only. **The API does not proxy, receive or
store file content**; Google Drive bytes continue to flow directly between the
desktop app and Drive.

### Authentication

Device routes expect `Authorization: Bearer <token>`. The user is resolved from
the credential on the server; user IDs in the body or query string are never
used for authorization.

Until `/auth/*` is implemented, the only authenticator is a development
placeholder that maps one static token to one user. It is off by default: if
either variable is unset, every device request returns 401. Do not use it in
production.

To try it locally, start the server first, since it runs the migrations that
create the `users` table. From the repository root:

```sh
docker compose up -d postgres

cd services/api
STORBYTE_DEV_AUTH_TOKEN=dev-token \
STORBYTE_DEV_AUTH_USER_ID=11111111-1111-1111-1111-111111111111 \
go run ./cmd/server
```

Then, in a second terminal at the repository root, create the matching user:

```sh
docker compose exec postgres psql -U storbyte -c \
  "INSERT INTO users (id, email) VALUES ('11111111-1111-1111-1111-111111111111', 'dev@example.com');"
```

### `POST /devices`

Registers a new device. `name` is required (1-100 characters); `platform` is
optional (up to 32 characters, default `windows`). Unknown fields, including
`id` and `userId`, are rejected. Each call creates a new device, so clients
should persist the returned `id`.

```sh
curl -X POST http://localhost:8080/devices \
  -H "Authorization: Bearer dev-token" \
  -d '{"name":"Work PC","platform":"windows"}'
```

`201 Created`

```json
{
  "id": "0b6f7a2e-6c59-4d5e-9a43-0f1a7b8c9d10",
  "name": "Work PC",
  "platform": "windows",
  "createdAt": "2026-01-01T00:00:00Z",
  "lastSeenAt": "2026-01-01T00:00:00Z"
}
```

`lastSeenAt` is set at registration. No endpoint refreshes it yet.

### `GET /devices`

Returns the caller's non-revoked devices, oldest first.

`200 OK`

```json
{ "devices": [] }
```

### `DELETE /devices/{id}`

Revokes one of the caller's devices. This is a soft revoke (`revoked_at` is set).

| Case | Response |
| --- | --- |
| Device belongs to the caller and is active | `204 No Content` |
| Device belongs to the caller and is already revoked | `204 No Content` (idempotent) |
| Device does not exist, or the ID is not a UUID | `404 Not Found` |
| Device belongs to another user | `404 Not Found` (indistinguishable from unknown) |

Revocation currently affects the device record only; it does not invalidate
credentials, which depends on `/auth/*`.

### Errors

Errors are JSON: `{"error":"<message>"}`.

| Status | Meaning |
| --- | --- |
| 400 | Invalid JSON, unknown field, or invalid `name` / `platform` |
| 401 | Missing or invalid credentials, or the authenticated user does not exist |
| 413 | Request body larger than 4 KiB |
| 500 | Unexpected server or database error (details are logged, not returned) |
| 503 | Server started without a database connection |

## Tests

From `services/api`:

```sh
go test ./...
go test -race ./...
go vet ./...
```

The table-driven HTTP tests use `httptest` and a small database-ping stub. They
exercise healthy, missing/failed-database and cancelled-request health paths,
the remaining registered stubs, device handlers and authorization, wrong methods and unknown paths without starting
PostgreSQL, contacting Google or requiring Windows/WinFsp.

Migrations and device persistence have an opt-in test against a real database
(use a disposable one):

```sh
STORBYTE_TEST_DATABASE_URL='postgres://storbyte:storbyte@localhost:5432/storbyte?sslmode=disable' \
go test ./internal/devices/ -v
```
