# Navision Gateway (Laravel for Rust)

Read-only HTTP gateway exposing allowlisted Microsoft Dynamics NAV (SQL Server) tables via keyset-paginated JSON endpoints for `smart-monitoring`.

Built with **Laravel for Rust** (`laravel-rust`) and **Tiberius** (pure-Rust async TDS/SQL Server driver — no Microsoft ODBC Driver 18 or `unixODBC` required).

## Endpoints

| Method | Path | Auth | Description |
| --- | --- | --- | --- |
| `GET` | `/up` | None | Container liveness probe (`200 OK`) |
| `GET` | `/api/v1/health` | Bearer Token | Tests live Navision SQL Server connectivity and reports latency |
| `GET` | `/api/v1/entities` | Bearer Token | Lists all 8 allowlisted Navision entities, columns, and filterable params |
| `GET` | `/api/v1/entities/{entity}` | Bearer Token | Keyset-paginated read (`?after=<hex>&limit=1000&filter[reference_number]=...`) |

## Quick Start on `wlr-dc-lnx01` (Docker on Host Port 80)

```bash
cp .env.example .env
# Edit .env:
#   APP_KEY=base64:$(openssl rand -base64 32)
#   GATEWAY_API_TOKEN=$(openssl rand -hex 32)
#   NAVISION_DB_HOST=192.168.3.221
#   NAVISION_DB_USERNAME=...
#   NAVISION_DB_PASSWORD=...
#   APP_URL=http://<gateway-host-or-ip>

docker compose up -d --build
```

Verify from the gateway host:

```bash
curl -s http://127.0.0.1/up
curl -s -H "Authorization: Bearer <GATEWAY_API_TOKEN>" http://127.0.0.1/api/v1/health
curl -s -H "Authorization: Bearer <GATEWAY_API_TOKEN>" "http://127.0.0.1/api/v1/entities/unit_of_measures?limit=5"
```

## Development & Tests

```bash
cargo test
cargo clippy --all-targets
```
