use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bb8::{ManageConnection, Pool};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use futures_util::TryStreamExt;
use rust_decimal::Decimal;
use serde_json::{Map, Number, Value};
use tiberius::{AuthMethod, Client, ColumnData, Config, EncryptionLevel, Query, Row};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use crate::config::navision::NavisionConfig;

use super::registry::FilterKind;
use super::types::{EntityPageRequest, EntityPageResponse, NavisionError, validate_cursor};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait NavisionDataSource: Send + Sync {
    fn ping(&self) -> BoxFuture<'_, Result<u128, NavisionError>>;
    fn fetch_page<'a>(
        &'a self,
        request: &'a EntityPageRequest,
    ) -> BoxFuture<'a, Result<EntityPageResponse, NavisionError>>;
}

pub struct TiberiusConnectionManager {
    config: NavisionConfig,
    last_error: Arc<Mutex<Option<String>>>,
}

impl TiberiusConnectionManager {
    fn build_tds_config(&self) -> Config {
        let mut tds = Config::new();
        tds.host(&self.config.host);
        tds.port(self.config.port);
        tds.database(&self.config.database);
        tds.authentication(AuthMethod::sql_server(
            &self.config.username,
            &self.config.password,
        ));

        if self.config.encrypt {
            tds.encryption(EncryptionLevel::Required);
        } else {
            tds.encryption(EncryptionLevel::Off);
        }

        if self.config.trust_server_certificate {
            tds.trust_cert();
        }

        tds
    }

    fn record_error(&self, message: String) {
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = Some(message);
        }
    }

    fn clear_error(&self) {
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = None;
        }
    }
}

impl ManageConnection for TiberiusConnectionManager {
    type Connection = Client<Compat<TcpStream>>;
    type Error = NavisionError;

    async fn connect(&self) -> Result<Self::Connection, Self::Error> {
        let tds = self.build_tds_config();
        let addr = tds.get_addr();

        let connect_timeout = Duration::from_secs(self.config.query_timeout_seconds.clamp(5, 15));
        let tcp = timeout(connect_timeout, TcpStream::connect(&addr))
            .await
            .map_err(|_| {
                let msg = format!("TCP connect to {addr} timed out");
                tracing::error!("{msg}");
                self.record_error(msg);
                NavisionError::Timeout
            })?
            .map_err(|err| {
                let msg = format!("TCP connect to {addr} failed: {err}");
                tracing::error!("{msg}");
                self.record_error(msg.clone());
                NavisionError::Connection(msg)
            })?;

        tcp.set_nodelay(true).map_err(|err| {
            let msg = format!("TCP set_nodelay failed: {err}");
            self.record_error(msg.clone());
            NavisionError::Connection(msg)
        })?;

        let client = timeout(connect_timeout, Client::connect(tds, tcp.compat_write()))
            .await
            .map_err(|_| {
                let msg = format!("TDS login/TLS handshake to {addr} timed out");
                tracing::error!("{msg}");
                self.record_error(msg);
                NavisionError::Timeout
            })?
            .map_err(|err| {
                let msg = format!("TDS login/TLS handshake to {addr} failed: {err}");
                tracing::error!("{msg}");
                self.record_error(msg.clone());
                NavisionError::Connection(msg)
            })?;

        self.clear_error();
        Ok(client)
    }

    async fn is_valid(&self, conn: &mut Self::Connection) -> Result<(), Self::Error> {
        conn.simple_query("SELECT 1")
            .await
            .map_err(|err| NavisionError::Connection(err.to_string()))?
            .into_results()
            .await
            .map_err(|err| NavisionError::Connection(err.to_string()))?;

        Ok(())
    }

    fn has_broken(&self, _conn: &mut Self::Connection) -> bool {
        false
    }
}

pub struct NavisionReader {
    config: NavisionConfig,
    pool: Pool<TiberiusConnectionManager>,
    last_connect_error: Arc<Mutex<Option<String>>>,
}

impl NavisionReader {
    pub fn new(config: NavisionConfig) -> Self {
        let last_connect_error = Arc::new(Mutex::new(None));
        let manager = TiberiusConnectionManager {
            config: config.clone(),
            last_error: Arc::clone(&last_connect_error),
        };

        let pool = Pool::builder()
            .max_size(config.pool_max_size.max(1))
            .connection_timeout(Duration::from_secs(config.query_timeout_seconds.clamp(5, 15)))
            .build_unchecked(manager);

        Self {
            config,
            pool,
            last_connect_error,
        }
    }

    fn format_pool_error(&self, err: impl std::fmt::Display) -> NavisionError {
        if let Ok(guard) = self.last_connect_error.lock()
            && let Some(ref detail) = *guard
        {
            return NavisionError::Connection(detail.clone());
        }

        NavisionError::Connection(err.to_string())
    }

    fn query_timeout(&self) -> Duration {
        Duration::from_secs(self.config.query_timeout_seconds.max(5))
    }

    async fn execute_ping(&self) -> Result<u128, NavisionError> {
        let started = Instant::now();
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|err| self.format_pool_error(err))?;

        timeout(self.query_timeout(), async {
            conn.simple_query("SELECT 1 AS ok")
                .await
                .map_err(|err| NavisionError::Query(err.to_string()))?
                .into_row()
                .await
                .map_err(|err| NavisionError::Query(err.to_string()))?;
            Ok::<(), NavisionError>(())
        })
        .await
        .map_err(|_| NavisionError::Timeout)??;

        Ok(started.elapsed().as_millis())
    }

    async fn execute_fetch_page(
        &self,
        request: &EntityPageRequest,
    ) -> Result<EntityPageResponse, NavisionError> {
        let def = request.entity.definition();
        let source_table = self.config.table_name(def.table_suffix);
        let validated_cursor = match request.after.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(validate_cursor(raw)?),
            _ => None,
        };

        let typed_filters = resolve_filters(def.filterable_columns, &request.filters)?;

        let select_cols: Vec<String> = def
            .columns
            .iter()
            .map(|col| quote_ident(col))
            .chain(std::iter::once(
                "CONVERT(VARCHAR(32), CAST([timestamp] AS VARBINARY(8)), 2) AS __rowversion"
                    .to_owned(),
            ))
            .collect();

        let nolock = if self.config.use_nolock {
            " WITH (NOLOCK)"
        } else {
            ""
        };

        let mut sql = format!(
            "SELECT TOP (@P1) {} FROM {}{}",
            select_cols.join(", "),
            quote_ident(&source_table),
            nolock
        );

        let mut where_clauses: Vec<String> = Vec::new();
        let mut param_index = 2usize;

        if validated_cursor.is_some() {
            where_clauses.push(format!(
                "[timestamp] > CONVERT(VARBINARY(MAX), @P{param_index}, 2)"
            ));
            param_index += 1;
        }

        for (column, _) in &typed_filters {
            where_clauses.push(format!("{} = @P{param_index}", quote_ident(column)));
            param_index += 1;
        }

        if !where_clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&where_clauses.join(" AND "));
        }

        sql.push_str(" ORDER BY [timestamp] ASC");

        let fetch_limit = request.limit.saturating_add(1) as i64;
        let mut query = Query::new(sql);
        query.bind(fetch_limit);

        if let Some(ref cursor) = validated_cursor {
            query.bind(cursor.as_str());
        }

        for (_, value) in &typed_filters {
            match value {
                BoundFilterValue::Text(text) => query.bind(text.as_str()),
                BoundFilterValue::Int32(num) => query.bind(*num),
            }
        }

        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|err| self.format_pool_error(err))?;

        let raw_rows: Vec<Row> = timeout(self.query_timeout(), async {
            let stream = query
                .query(&mut conn)
                .await
                .map_err(|err| NavisionError::Query(err.to_string()))?;
            let mut rows = Vec::with_capacity(request.limit.saturating_add(1));
            let mut row_stream = stream.into_row_stream();
            while let Some(row) = row_stream
                .try_next()
                .await
                .map_err(|err| NavisionError::Query(err.to_string()))?
            {
                rows.push(row);
            }
            Ok::<Vec<Row>, NavisionError>(rows)
        })
        .await
        .map_err(|_| NavisionError::Timeout)??;

        let has_more = raw_rows.len() > request.limit;
        let mut rows: Vec<Map<String, Value>> = raw_rows
            .into_iter()
            .take(request.limit)
            .map(row_to_json_map)
            .collect();

        if def.enriches_bom_item_links && !rows.is_empty() {
            self.attach_bom_linked_items(&mut conn, &mut rows).await?;
        }

        let next_cursor = rows.iter().fold(None::<String>, |acc, row| {
            let rv = row.get("__rowversion").and_then(Value::as_str)?;
            match acc {
                Some(prev) if prev.as_str() >= rv => Some(prev),
                _ => Some(rv.to_owned()),
            }
        });

        let count = rows.len();

        Ok(EntityPageResponse {
            entity: def.name,
            source_table,
            rows,
            count,
            next_cursor,
            has_more,
        })
    }

    async fn attach_bom_linked_items(
        &self,
        conn: &mut Client<Compat<TcpStream>>,
        rows: &mut [Map<String, Value>],
    ) -> Result<(), NavisionError> {
        let mut bom_nos: Vec<String> = rows
            .iter()
            .filter_map(|row| row.get("No_").and_then(Value::as_str))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        bom_nos.sort();
        bom_nos.dedup();

        let mut links: HashMap<String, Vec<String>> = HashMap::new();
        let item_table = self.config.table_name("Item");
        let nolock = if self.config.use_nolock {
            " WITH (NOLOCK)"
        } else {
            ""
        };

        for chunk in bom_nos.chunks(500) {
            let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("@P{i}")).collect();
            let sql = format!(
                "SELECT [No_], [Production BOM No_] FROM {}{} WHERE [Production BOM No_] IN ({})",
                quote_ident(&item_table),
                nolock,
                placeholders.join(", ")
            );

            let mut query = Query::new(sql);
            for bom_no in chunk {
                query.bind(bom_no.as_str());
            }

            let pair_rows: Vec<Row> = timeout(self.query_timeout(), async {
                let stream = query
                    .query(conn)
                    .await
                    .map_err(|err| NavisionError::Query(err.to_string()))?;
                let mut collected = Vec::new();
                let mut row_stream = stream.into_row_stream();
                while let Some(row) = row_stream
                    .try_next()
                    .await
                    .map_err(|err| NavisionError::Query(err.to_string()))?
                {
                    collected.push(row);
                }
                Ok::<Vec<Row>, NavisionError>(collected)
            })
            .await
            .map_err(|_| NavisionError::Timeout)??;

            for pair in pair_rows {
                let item_no = pair
                    .try_get::<&str, _>(0)
                    .ok()
                    .flatten()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let bom_no = pair
                    .try_get::<&str, _>(1)
                    .ok()
                    .flatten()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());

                if let (Some(item), Some(bom)) = (item_no, bom_no) {
                    let entry = links.entry(bom.to_owned()).or_default();
                    if !entry.iter().any(|existing| existing == item) {
                        entry.push(item.to_owned());
                    }
                }
            }
        }

        for row in rows.iter_mut() {
            let item_nos = row
                .get("No_")
                .and_then(Value::as_str)
                .map(str::trim)
                .and_then(|bom| links.get(bom))
                .cloned()
                .unwrap_or_default();

            row.insert(
                "__linked_item_nos".to_owned(),
                Value::Array(item_nos.into_iter().map(Value::String).collect()),
            );
        }

        Ok(())
    }
}

impl NavisionDataSource for NavisionReader {
    fn ping(&self) -> BoxFuture<'_, Result<u128, NavisionError>> {
        Box::pin(self.execute_ping())
    }

    fn fetch_page<'a>(
        &'a self,
        request: &'a EntityPageRequest,
    ) -> BoxFuture<'a, Result<EntityPageResponse, NavisionError>> {
        Box::pin(self.execute_fetch_page(request))
    }
}

enum BoundFilterValue {
    Text(String),
    Int32(i32),
}

fn resolve_filters(
    allowed: &[super::registry::FilterColumn],
    incoming: &BTreeMap<String, String>,
) -> Result<Vec<(&'static str, BoundFilterValue)>, NavisionError> {
    let mut resolved = Vec::with_capacity(incoming.len());

    for (param, raw_value) in incoming {
        let Some(spec) = allowed.iter().find(|f| f.param == param) else {
            return Err(NavisionError::InvalidFilter {
                param: param.clone(),
                reason: "filter parameter is not allowed for this entity".into(),
            });
        };

        let trimmed = raw_value.trim();
        if trimmed.is_empty() {
            continue;
        }

        let bound = match spec.kind {
            FilterKind::Text => BoundFilterValue::Text(trimmed.to_owned()),
            FilterKind::Int32 => {
                let parsed = trimmed.parse::<i32>().map_err(|_| NavisionError::InvalidFilter {
                    param: param.clone(),
                    reason: "must be a valid 32-bit integer".into(),
                })?;
                BoundFilterValue::Int32(parsed)
            }
        };

        resolved.push((spec.column, bound));
    }

    Ok(resolved)
}

fn quote_ident(identifier: &str) -> String {
    format!("[{}]", identifier.replace(']', "]]"))
}

fn row_to_json_map(row: Row) -> Map<String, Value> {
    let mut map = Map::with_capacity(row.len());
    let columns: Vec<String> = row.columns().iter().map(|c| c.name().to_owned()).collect();

    for (idx, name) in columns.into_iter().enumerate() {
        let value = column_to_json(&row, idx);
        map.insert(name, value);
    }

    map
}

fn column_to_json(row: &Row, idx: usize) -> Value {
    let Some((_, cell)) = row.cells().nth(idx) else {
        return Value::Null;
    };

    match cell {
        ColumnData::U8(v) => v.map(Value::from).unwrap_or(Value::Null),
        ColumnData::I16(v) => v.map(Value::from).unwrap_or(Value::Null),
        ColumnData::I32(v) => v.map(Value::from).unwrap_or(Value::Null),
        ColumnData::I64(v) => v.map(Value::from).unwrap_or(Value::Null),
        ColumnData::F32(v) => v
            .and_then(|f| Number::from_f64(f64::from(f)))
            .map(Value::Number)
            .unwrap_or(Value::Null),
        ColumnData::F64(v) => v
            .and_then(Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        ColumnData::Bit(v) => v.map(Value::Bool).unwrap_or(Value::Null),
        ColumnData::String(v) => v
            .as_deref()
            .map(|s| Value::String(s.to_owned()))
            .unwrap_or(Value::Null),
        ColumnData::Guid(v) => v
            .map(|g| Value::String(g.to_string()))
            .unwrap_or(Value::Null),
        ColumnData::Binary(v) => v
            .as_deref()
            .map(|bytes| Value::String(bytes_to_hex_upper(bytes)))
            .unwrap_or(Value::Null),
        ColumnData::Numeric(_) => row
            .try_get::<Decimal, _>(idx)
            .ok()
            .flatten()
            .map(|d| Value::String(d.normalize().to_string()))
            .unwrap_or(Value::Null),
        ColumnData::DateTime(_) | ColumnData::SmallDateTime(_) | ColumnData::DateTime2(_) => row
            .try_get::<NaiveDateTime, _>(idx)
            .ok()
            .flatten()
            .map(|dt| Value::String(dt.format("%Y-%m-%d %H:%M:%S").to_string()))
            .unwrap_or(Value::Null),
        ColumnData::Date(_) => row
            .try_get::<NaiveDate, _>(idx)
            .ok()
            .flatten()
            .map(|d| Value::String(d.format("%Y-%m-%d").to_string()))
            .unwrap_or(Value::Null),
        ColumnData::Time(_) => row
            .try_get::<NaiveTime, _>(idx)
            .ok()
            .flatten()
            .map(|t| Value::String(t.format("%H:%M:%S").to_string()))
            .unwrap_or(Value::Null),
        ColumnData::DateTimeOffset(_) => row
            .try_get::<chrono::DateTime<chrono::FixedOffset>, _>(idx)
            .ok()
            .flatten()
            .map(|dt| Value::String(dt.to_rfc3339()))
            .unwrap_or(Value::Null),
        ColumnData::Xml(v) => v
            .as_ref()
            .map(|x| Value::String(x.to_string()))
            .unwrap_or(Value::Null),
    }
}

fn bytes_to_hex_upper(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}
