use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(crate) const initial_balance: u64 = 9_000_000;
const max_integer: u64 = 9_007_199_254_740_991;
const max_json: usize = 1024 * 1024;
const max_metadata_batch: usize = 8 * max_json;
const max_metadata_bytes: usize = 16 * max_json;
const max_metadata_rows: usize = 4096;

pub(crate) type ShopResult<T> = Result<T, ShopError>;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ShopError {
    #[error("invalid local purchase: {0}")]
    Invalid(&'static str),
    #[error("local ledger state is invalid: {0}")]
    State(&'static str),
    #[error("local sqlite operation {operation} failed with code {code}")]
    Sqlite { operation: &'static str, code: i32 },
    #[error("insufficient local Robux")]
    InsufficientBalance,
    #[error("request id was already used for a different local purchase")]
    IdempotencyConflict,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub(crate) enum ItemKind {
    Asset,
    Bundle,
    Outfit,
}

impl ItemKind {
    pub(crate) fn as_str(self) -> &'static str {

        match self {

            Self::Asset => "Asset",
            Self::Bundle => "Bundle",
            Self::Outfit => "Outfit",

        }

    }

    fn parse(value: &str) -> ShopResult<Self> {

        match value {

            "Asset" => Ok(Self::Asset),
            "Bundle" => Ok(Self::Bundle),
            "Outfit" => Ok(Self::Outfit),
            _ => Err(ShopError::State("unknown owned item kind")),

        }

    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ItemRef {
    pub(crate) kind: ItemKind,
    pub(crate) id: u64,
}

impl ItemRef {
    fn check(self) -> ShopResult<()> {

        if !(1..=max_integer).contains(&self.id) {
            return Err(ShopError::Invalid("item id must be a positive safe integer"));
        }
        Ok(())

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metadata {
    pub(crate) kind: ItemKind,
    pub(crate) id: u64,
    pub(crate) value: Value,
}

#[derive(Clone, Debug)]
pub(crate) struct Purchase {
    pub(crate) request_id: String,
    pub(crate) item: ItemRef,
    pub(crate) price: u64,
    pub(crate) currency: String,
    pub(crate) contents: Vec<ItemRef>,
    pub(crate) metadata: Vec<Metadata>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PurchaseStatus {
    Purchased,
    AlreadyOwned,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Receipt {
    pub(crate) local_only: bool,
    pub(crate) transaction_id: String,
    pub(crate) request_key: String,
    pub(crate) status: PurchaseStatus,
    pub(crate) item: ItemRef,
    pub(crate) currency: String,
    pub(crate) price: u64,
    pub(crate) charged: u64,
    pub(crate) balance_before: u64,
    pub(crate) balance_after: u64,
    pub(crate) acquired: Vec<ItemRef>,
}

struct StoredMetadata {
    item: ItemRef,
    text: String,
}

pub(crate) struct LocalShop {
    database: Mutex<Database>,
}

impl LocalShop {
    pub(crate) fn open(path: &Path) -> ShopResult<Self> {

        let database = Database::open(path)?;
        database.execute("PRAGMA foreign_keys = ON", &[])?;
        database.execute("PRAGMA synchronous = FULL", &[])?;
        let transaction = Transaction::begin(&database)?;
        let version = database.integer("PRAGMA user_version", &[])?;
        if !(0..=3).contains(&version) {
            return Err(ShopError::State("unsupported ledger version"));
        }
        for sql in [
            "CREATE TABLE IF NOT EXISTS local_wallet (id INTEGER PRIMARY KEY CHECK (id = 1), \
             balance INTEGER NOT NULL CHECK (typeof(balance) = 'integer' AND balance BETWEEN 0 AND 9007199254740991))",
            "CREATE TABLE IF NOT EXISTS local_transactions (transaction_id TEXT PRIMARY KEY, \
             request_key TEXT NOT NULL UNIQUE, fingerprint TEXT NOT NULL, receipt TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS local_owned (kind TEXT NOT NULL CHECK (kind IN ('Asset', 'Bundle', 'Outfit')), \
             item_id INTEGER NOT NULL CHECK (typeof(item_id) = 'integer' AND item_id BETWEEN 1 AND 9007199254740991), \
             transaction_id TEXT NOT NULL REFERENCES local_transactions(transaction_id), PRIMARY KEY (kind, item_id))",
            "CREATE TABLE IF NOT EXISTS local_avatar (id INTEGER PRIMARY KEY CHECK (id = 1), value TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS local_metadata (kind TEXT NOT NULL, item_id INTEGER NOT NULL, value TEXT NOT NULL, \
             byte_count INTEGER NOT NULL CHECK (byte_count BETWEEN 2 AND 1048576), PRIMARY KEY (kind, item_id), \
             FOREIGN KEY (kind, item_id) REFERENCES local_owned(kind, item_id))",
            "CREATE TABLE IF NOT EXISTS local_topups (transaction_id TEXT PRIMARY KEY, \
             request_key TEXT NOT NULL UNIQUE, fingerprint TEXT NOT NULL, receipt TEXT NOT NULL)",
        ] {
            database.execute(sql, &[])?;
        }
        database.execute(
            "INSERT OR IGNORE INTO local_wallet(id, balance) VALUES (1, ?)",
            &[Param::Integer(initial_balance as i64)],
        )?;
        database.execute("PRAGMA user_version = 3", &[])?;
        transaction.commit()?;
        Ok(Self { database: Mutex::new(database) })

    }

    fn lock(&self) -> ShopResult<MutexGuard<'_, Database>> {

        self.database.lock().map_err(|_| ShopError::State("ledger connection is poisoned"))

    }

    pub(crate) fn close(self) -> ShopResult<()> {

        self.database.into_inner().map_err(|_| ShopError::State("ledger connection is poisoned"))?.close()

    }

    pub(crate) fn balance(&self) -> ShopResult<u64> {

        let database = self.lock()?;
        balance(&database)

    }

    pub(crate) fn owns(&self, item: &ItemRef) -> ShopResult<bool> {

        item.check()?;
        let database = self.lock()?;
        owns(&database, *item)

    }

    pub(crate) fn owned(&self, kind: Option<ItemKind>) -> ShopResult<Vec<ItemRef>> {

        let database = self.lock()?;
        let mut statement = database.prepare(if kind.is_some() {
            "SELECT kind, item_id FROM local_owned WHERE kind = ? ORDER BY kind, item_id"
        } else {
            "SELECT kind, item_id FROM local_owned ORDER BY kind, item_id"
        })?;
        if let Some(kind) = kind {
            statement.bind(&[Param::Text(kind.as_str())])?;
        }
        let mut items = Vec::new();
        while statement.step()? {
            items.push(read_item(&statement)?);
        }
        statement.finish()?;
        Ok(items)

    }

    pub(crate) fn receipt(&self, request_id: &str) -> ShopResult<Option<Receipt>> {

        let key = request_key(request_id)?;
        let database = self.lock()?;
        database
            .optional_text(
                "SELECT receipt FROM local_transactions WHERE request_key = ?",
                &[Param::Text(&key)],
                max_json,
            )?
            .map(|text| parse_receipt(&text))
            .transpose()

    }

    pub(crate) fn read_avatar(&self) -> ShopResult<Option<Value>> {

        let database = self.lock()?;
        let Some(text) = database.optional_text("SELECT value FROM local_avatar WHERE id = 1", &[], max_json)? else {
            return Ok(None);
        };
        let value = parse_json(&text)?;
        avatar_json(&value)?;
        Ok(Some(value))

    }

    pub(crate) fn save_avatar(&self, value: &Value) -> ShopResult<()> {

        let text = avatar_json(value)?;
        self.lock()?.execute(
            "INSERT INTO local_avatar(id, value) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET value = excluded.value",
            &[Param::Text(&text)],
        )?;
        Ok(())

    }

    pub(crate) fn read_metadata(&self) -> ShopResult<Vec<Metadata>> {

        let database = self.lock()?;
        let mut statement =
            database.prepare("SELECT kind, item_id, value FROM local_metadata ORDER BY kind, item_id")?;
        let mut output = Vec::new();
        let mut bytes = 0usize;
        while statement.step()? {

            let item = read_item(&statement)?;
            let text = statement.text(2, max_json)?;
            bytes = bytes.checked_add(text.len()).ok_or(ShopError::State("metadata size overflow"))?;
            if output.len() >= max_metadata_rows || bytes > max_metadata_bytes {
                return Err(ShopError::State("metadata cache exceeds its bound"));
            }
            let value = parse_json(&text)?;
            if !value.is_object() {
                return Err(ShopError::State("metadata is not an object"));
            }
            public_json(&value, max_json)?;
            output.push(Metadata { kind: item.kind, id: item.id, value });

        }
        statement.finish()?;
        Ok(output)

    }

    pub(crate) fn save_metadata(&self, metadata: &Metadata) -> ShopResult<bool> {

        let item = ItemRef { kind: metadata.kind, id: metadata.id };
        let records = metadata_records(std::slice::from_ref(metadata), &BTreeSet::from([item]))?;
        let database = self.lock()?;
        let transaction = Transaction::begin(&database)?;
        let saved = write_metadata(&database, &records)?;
        transaction.commit()?;
        Ok(saved != 0)

    }

    pub(crate) fn purchase(&self, input: &Purchase) -> ShopResult<Receipt> {

        input.item.check()?;
        let key = request_key(&input.request_id)?;
        if input.price > max_integer || input.currency != "Robux" || input.contents.len() > 256 {
            return Err(ShopError::Invalid("price, currency or contents are invalid"));
        }
        let mut references = BTreeSet::from([input.item]);
        for item in &input.contents {

            item.check()?;
            references.insert(*item);

        }
        let metadata = metadata_records(&input.metadata, &references)?;
        let fingerprint = format!("{:x}", Sha256::digest(public_json(&json!({
            "item": input.item, "price": input.price, "currency": input.currency, "items": references,
        }), max_json)?.as_bytes()));
        let database = self.lock()?;
        let transaction = Transaction::begin(&database)?;
        let previous = {

            let mut statement =
                database.prepare("SELECT fingerprint, receipt FROM local_transactions WHERE request_key = ?")?;
            statement.bind(&[Param::Text(&key)])?;
            let previous = if statement.step()? {
                Some((statement.text(0, 64)?, statement.text(1, max_json)?))
            } else {
                None
            };
            statement.finish()?;
            previous

        };
        if let Some((previous_fingerprint, text)) = previous {

            if previous_fingerprint != fingerprint {
                return Err(ShopError::IdempotencyConflict);
            }
            let receipt = parse_receipt(&text)?;
            write_metadata(&database, &metadata)?;
            transaction.commit()?;
            return Ok(receipt);

        }
        let before = balance(&database)?;
        let already_owned = owns(&database, input.item)?;
        let charged = if already_owned { 0 } else { input.price };
        if charged > before {
            return Err(ShopError::InsufficientBalance);
        }
        let mut acquired = Vec::new();
        if !already_owned {
            for item in references {
                if !owns(&database, item)? {
                    acquired.push(item);
                }
            }
        }
        let receipt = Receipt {
            local_only: true,
            transaction_id: uuid::Uuid::new_v4().to_string(),
            request_key: key,
            status: if already_owned {
                PurchaseStatus::AlreadyOwned
            } else {
                PurchaseStatus::Purchased
            },
            item: input.item,
            currency: input.currency.clone(),
            price: input.price,
            charged,
            balance_before: before,
            balance_after: before - charged,
            acquired,
        };
        let text = serde_json::to_string(&receipt).map_err(|_| ShopError::State("receipt encoding failed"))?;
        database.execute(
            "INSERT INTO local_transactions(transaction_id, request_key, fingerprint, receipt) VALUES (?, ?, ?, ?)",
            &[
                Param::Text(&receipt.transaction_id),
                Param::Text(&receipt.request_key),
                Param::Text(&fingerprint),
                Param::Text(&text),
            ],
        )?;
        if database.execute(
            "UPDATE local_wallet SET balance = balance - ? WHERE id = 1 AND balance >= ?",
            &[Param::Integer(charged as i64), Param::Integer(charged as i64)],
        )? != 1
        {
            return Err(ShopError::State("wallet changed unexpectedly"));
        }
        for item in &receipt.acquired {
            database.execute(
                "INSERT INTO local_owned(kind, item_id, transaction_id) VALUES (?, ?, ?)",
                &[
                    Param::Text(item.kind.as_str()),
                    Param::Integer(item.id as i64),
                    Param::Text(&receipt.transaction_id),
                ],
            )?;
        }
        write_metadata(&database, &metadata)?;
        transaction.commit()?;
        Ok(receipt)

    }
}

fn request_key(value: &str) -> ShopResult<String> {

    if value.is_empty()
        || value.len() > 128
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'-'))
    {
        return Err(ShopError::Invalid("request id must contain 1..128 ASCII identifier characters"));
    }
    Ok(format!("{:x}", Sha256::digest(value.as_bytes())))

}

fn public_json(value: &Value, limit: usize) -> ShopResult<String> {

    let mut pending = vec![(value, 0usize)];
    let mut nodes = 0usize;
    while let Some((value, depth)) = pending.pop() {

        nodes += 1;
        if depth > 32 || nodes > 65_536 {
            return Err(ShopError::Invalid("JSON structure exceeds its bound"));
        }
        match value {

            Value::Object(fields) => pending.extend(fields.values().map(|value| (value, depth + 1))),
            Value::Array(values) => pending.extend(values.iter().map(|value| (value, depth + 1))),
            Value::Number(number) if !number.as_f64().is_some_and(f64::is_finite) => {
                return Err(ShopError::Invalid("JSON numbers must be finite"));
            }
            _ => {}

        }

    }
    // sorted keys keep request fingerprints compatible with the local Python ledger.
    fn ordered(value: &Value) -> Value {

        match value {

            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, value)| (key.clone(), ordered(value)))
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect(),
            ),
            Value::Array(values) => Value::Array(values.iter().map(ordered).collect()),
            _ => value.clone(),

        }

    }
    let text = serde_json::to_string(&ordered(value)).map_err(|_| ShopError::Invalid("JSON encoding failed"))?;
    if text.len() > limit {
        return Err(ShopError::Invalid("JSON exceeds its byte bound"));
    }
    Ok(text)

}

fn parse_json(text: &str) -> ShopResult<Value> {

    if text.len() > max_json {
        return Err(ShopError::State("stored JSON exceeds its bound"));
    }
    serde_json::from_str(text).map_err(|_| ShopError::State("stored JSON is invalid"))

}

fn avatar_json(value: &Value) -> ShopResult<String> {

    let fields = value.as_object().ok_or(ShopError::Invalid("avatar must be an object"))?;
    if fields.len() != 2 || !fields.contains_key("assets") || !fields.contains_key("scales") {
        return Err(ShopError::Invalid("avatar accepts only assets and scales"));
    }
    let assets = value["assets"].as_array().ok_or(ShopError::Invalid("avatar assets must be an array"))?;
    if assets.len() > 256 {
        return Err(ShopError::Invalid("avatar has more than 256 assets"));
    }
    let mut ids = BTreeSet::new();
    for asset in assets {

        let id = asset
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| (1..=max_integer).contains(id))
            .ok_or(ShopError::Invalid("avatar asset id is invalid"))?;
        if !ids.insert(id) {
            return Err(ShopError::Invalid("avatar asset ids are duplicated"));
        }

    }
    let scales = value["scales"].as_object().ok_or(ShopError::Invalid("avatar scales must be an object"))?;
    if scales.len() != 6
        || !["height", "width", "depth", "head", "proportion", "bodyType"]
            .iter()
            .all(|key| scales.contains_key(*key))
        || !scales
            .values()
            .all(|value| value.as_f64().is_some_and(|value| value.is_finite() && (0.0..=10.0).contains(&value)))
    {
        return Err(ShopError::Invalid("avatar scales must be six finite numbers in 0..10"));
    }
    public_json(value, max_json)

}

fn metadata_records(values: &[Metadata], references: &BTreeSet<ItemRef>) -> ShopResult<Vec<StoredMetadata>> {

    if values.len() > 257 {
        return Err(ShopError::Invalid("metadata has more than 257 records"));
    }
    let mut records = BTreeMap::new();
    let mut bytes = 2usize;
    for (index, value) in values.iter().enumerate() {

        let item = ItemRef { kind: value.kind, id: value.id };
        item.check()?;
        if !references.contains(&item) || !value.value.is_object() {
            return Err(ShopError::Invalid("metadata must be a public object for a purchased reference"));
        }
        let text = public_json(&value.value, max_json)?;
        let envelope = serde_json::to_string(&item).map_err(|_| ShopError::Invalid("metadata reference is invalid"))?;
        bytes += envelope.len() + 9 + text.len() + usize::from(index != 0);
        if bytes > max_metadata_batch {
            return Err(ShopError::Invalid("metadata batch exceeds 8 MiB"));
        }
        records.insert(item, text);

    }
    Ok(records.into_iter().map(|(item, text)| StoredMetadata { item, text }).collect())

}

fn balance(database: &Database) -> ShopResult<u64> {

    let value = database.integer("SELECT balance FROM local_wallet WHERE id = 1", &[])?;
    if !(0..=max_integer as i64).contains(&value) {
        return Err(ShopError::State("wallet balance is invalid"));
    }
    Ok(value as u64)

}

fn owns(database: &Database, item: ItemRef) -> ShopResult<bool> {

    let mut statement = database.prepare("SELECT 1 FROM local_owned WHERE kind = ? AND item_id = ?")?;
    statement.bind(&[Param::Text(item.kind.as_str()), Param::Integer(item.id as i64)])?;
    let owned = statement.step()?;
    statement.finish()?;
    Ok(owned)

}

fn parse_receipt(text: &str) -> ShopResult<Receipt> {

    let receipt: Receipt = serde_json::from_str(text).map_err(|_| ShopError::State("stored receipt is invalid"))?;
    if !receipt.local_only
        || receipt.currency != "Robux"
        || receipt.price > max_integer
        || receipt.acquired.len() > 257
        || receipt.balance_before > max_integer
        || receipt.balance_after > receipt.balance_before
        || receipt.charged != receipt.balance_before - receipt.balance_after
    {
        return Err(ShopError::State("stored receipt values are invalid"));
    }
    receipt.item.check()?;
    for item in &receipt.acquired {
        item.check()?;
    }
    Ok(receipt)

}

fn write_metadata(database: &Database, records: &[StoredMetadata]) -> ShopResult<usize> {

    let mut saved = 0;
    for record in records {

        if !owns(database, record.item)? {
            continue;
        }
        database.execute(
            "INSERT INTO local_metadata(kind, item_id, value, byte_count) VALUES (?, ?, ?, ?) \
             ON CONFLICT(kind, item_id) DO UPDATE SET value = excluded.value, byte_count = excluded.byte_count",
            &[
                Param::Text(record.item.kind.as_str()),
                Param::Integer(record.item.id as i64),
                Param::Text(&record.text),
                Param::Integer(record.text.len() as i64),
            ],
        )?;
        saved += 1;

    }
    let mut statement = database.prepare("SELECT COUNT(*), COALESCE(SUM(byte_count), 0) FROM local_metadata")?;
    if !statement.step()? {
        return Err(ShopError::State("metadata accounting is missing"));
    }
    let count = statement.integer(0)?;
    let bytes = statement.integer(1)?;
    statement.finish()?;
    if !(0..=max_metadata_rows as i64).contains(&count) || !(0..=max_metadata_bytes as i64).contains(&bytes) {
        return Err(ShopError::Invalid("metadata cache exceeds 4096 records or 16 MiB"));
    }
    Ok(saved)

}

fn read_item(statement: &Statement<'_>) -> ShopResult<ItemRef> {

    let kind = ItemKind::parse(&statement.text(0, 16)?)?;
    let id = statement.integer(1)?;
    if !(1..=max_integer as i64).contains(&id) {
        return Err(ShopError::State("owned item id is invalid"));
    }
    Ok(ItemRef { kind, id: id as u64 })

}

#[repr(C)]
struct Sqlite {
    _private: [u8; 0],
}

#[repr(C)]
struct SqliteStatement {
    _private: [u8; 0],
}

// sdk 10.0.26100.0 um/winsqlite/winsqlite3.h uses stdcall for these fixed-argument exports.
#[link(name = "winsqlite3")]
unsafe extern "system" {
    fn sqlite3_open_v2(path: *const c_char, database: *mut *mut Sqlite, flags: c_int, vfs: *const c_char) -> c_int;

    fn sqlite3_close(database: *mut Sqlite) -> c_int;

    fn sqlite3_busy_timeout(database: *mut Sqlite, milliseconds: c_int) -> c_int;

    fn sqlite3_threadsafe() -> c_int;

    fn sqlite3_changes(database: *mut Sqlite) -> c_int;

    fn sqlite3_prepare_v2(
        database: *mut Sqlite,
        sql: *const c_char,
        bytes: c_int,
        statement: *mut *mut SqliteStatement,
        tail: *mut *const c_char,
    ) -> c_int;

    fn sqlite3_bind_text(
        statement: *mut SqliteStatement,
        index: c_int,
        text: *const c_char,
        bytes: c_int,
        destructor: Option<unsafe extern "system" fn(*mut c_void)>,
    ) -> c_int;

    fn sqlite3_bind_int64(statement: *mut SqliteStatement, index: c_int, value: i64) -> c_int;

    fn sqlite3_column_count(statement: *mut SqliteStatement) -> c_int;

    fn sqlite3_column_type(statement: *mut SqliteStatement, column: c_int) -> c_int;

    fn sqlite3_column_int64(statement: *mut SqliteStatement, column: c_int) -> i64;

    fn sqlite3_column_text(statement: *mut SqliteStatement, column: c_int) -> *const u8;

    fn sqlite3_column_bytes(statement: *mut SqliteStatement, column: c_int) -> c_int;

    fn sqlite3_step(statement: *mut SqliteStatement) -> c_int;

    fn sqlite3_finalize(statement: *mut SqliteStatement) -> c_int;
}

struct Database {
    handle: Option<NonNull<Sqlite>>,
}

// fullmutex connections are serialized by sqlite; LocalShop also holds its mutex for every operation.
unsafe impl Send for Database {}

enum Param<'a> {
    Integer(i64),
    Text(&'a str),
}

impl Database {
    fn open(path: &Path) -> ShopResult<Self> {

        // this build must support mutexes before a connection can be moved behind LocalShop's mutex.
        if unsafe { sqlite3_threadsafe() } == 0 {
            return Err(ShopError::State("system sqlite was built without thread safety"));
        }
        if !path.is_absolute() {
            return Err(ShopError::Invalid("ledger path must be absolute"));
        }
        let path = path.to_str().ok_or(ShopError::Invalid("ledger path must be valid UTF-8"))?;
        let path = CString::new(path).map_err(|_| ShopError::Invalid("ledger path contains a null byte"))?;
        let mut handle = ptr::null_mut();
        // the filename lives through the call; output is owned even if sqlite reports an open failure.
        let code = unsafe { sqlite3_open_v2(path.as_ptr(), &mut handle, 0x2 | 0x4 | 0x10000, ptr::null()) };
        let database = Self { handle: NonNull::new(handle) };
        check_sqlite(code, "open")?;
        let handle = database.handle()?;
        // the owned connection is live and no statements have been created yet.
        check_sqlite(unsafe { sqlite3_busy_timeout(handle, 5000) }, "busy timeout")?;
        Ok(database)

    }

    fn handle(&self) -> ShopResult<*mut Sqlite> {

        self.handle.map(NonNull::as_ptr).ok_or(ShopError::State("ledger connection is closed"))

    }

    fn close(mut self) -> ShopResult<()> {

        self.close_inner()

    }

    fn close_inner(&mut self) -> ShopResult<()> {

        if let Some(handle) = self.handle {

            // every statement borrows this connection, so no statement can outlive or overlap its close.
            check_sqlite(unsafe { sqlite3_close(handle.as_ptr()) }, "close")?;
            self.handle = None;

        }
        Ok(())

    }

    fn prepare(&self, sql: &str) -> ShopResult<Statement<'_>> {

        let sql = CString::new(sql).map_err(|_| ShopError::State("SQL contains a null byte"))?;
        let bytes = i32::try_from(sql.as_bytes_with_nul().len()).map_err(|_| ShopError::State("SQL is too large"))?;
        let mut handle = ptr::null_mut();
        // SQL is a live nul-terminated buffer; only private, single-statement SQL reaches this method.
        let code = unsafe { sqlite3_prepare_v2(self.handle()?, sql.as_ptr(), bytes, &mut handle, ptr::null_mut()) };
        let statement = Statement {
            _database: self,
            handle: NonNull::new(handle),
            buffers: Vec::new(),
            row: false,
        };
        check_sqlite(code, "prepare")?;
        if statement.handle.is_none() {
            return Err(ShopError::State("SQL did not produce a statement"));
        }
        Ok(statement)

    }

    fn execute(&self, sql: &str, params: &[Param<'_>]) -> ShopResult<i32> {

        let mut statement = self.prepare(sql)?;
        statement.bind(params)?;
        while statement.step()? {}
        statement.finish()?;
        // changes belongs to this connection and no other owner can use it while the ledger is locked.
        Ok(unsafe { sqlite3_changes(self.handle()?) })

    }

    fn integer(&self, sql: &str, params: &[Param<'_>]) -> ShopResult<i64> {

        let mut statement = self.prepare(sql)?;
        statement.bind(params)?;
        if !statement.step()? {
            return Err(ShopError::State("integer row is missing"));
        }
        let value = statement.integer(0)?;
        statement.finish()?;
        Ok(value)

    }

    fn optional_text(&self, sql: &str, params: &[Param<'_>], limit: usize) -> ShopResult<Option<String>> {

        let mut statement = self.prepare(sql)?;
        statement.bind(params)?;
        let value = if statement.step()? {
            Some(statement.text(0, limit)?)
        } else {
            None
        };
        statement.finish()?;
        Ok(value)

    }
}

impl Drop for Database {
    fn drop(&mut self) {

        let _ = self.close_inner();

    }
}

struct Statement<'a> {
    _database: &'a Database,
    handle: Option<NonNull<SqliteStatement>>,
    buffers: Vec<CString>,
    row: bool,
}

impl Statement<'_> {
    fn handle(&self) -> ShopResult<*mut SqliteStatement> {

        self.handle.map(NonNull::as_ptr).ok_or(ShopError::State("statement is finalized"))

    }

    fn bind(&mut self, values: &[Param<'_>]) -> ShopResult<()> {

        for (index, value) in values.iter().enumerate() {

            let index = i32::try_from(index + 1).map_err(|_| ShopError::State("too many SQL parameters"))?;
            let handle = self.handle()?;
            let code = match value {

                // this live statement has not been stepped and the index is one-based.
                Param::Integer(value) => unsafe { sqlite3_bind_int64(handle, index, *value) },
                Param::Text(value) => {

                    let text =
                        CString::new(*value).map_err(|_| ShopError::Invalid("SQL value contains a null byte"))?;
                    let size = i32::try_from(value.len()).map_err(|_| ShopError::Invalid("SQL value is too large"))?;
                    self.buffers.push(text);
                    let text = self.buffers.last().ok_or(ShopError::State("SQL text buffer disappeared"))?;
                    // null destructor is SQLITE_STATIC; buffers remain allocated until after finalize, including errors.
                    unsafe { sqlite3_bind_text(handle, index, text.as_ptr(), size, None) }

                }

            };
            check_sqlite(code, "bind")?;

        }
        Ok(())

    }

    fn step(&mut self) -> ShopResult<bool> {

        // the statement and all static text bindings remain live through step.
        let code = unsafe { sqlite3_step(self.handle()?) };
        self.row = code == 100;
        match code {

            100 => Ok(true),
            101 => Ok(false),
            code => Err(ShopError::Sqlite { operation: "step", code }),

        }

    }

    fn integer(&self, column: i32) -> ShopResult<i64> {

        let handle = self.column(column, 1)?;
        // the current row contains an integer at this fixed column.
        Ok(unsafe { sqlite3_column_int64(handle, column) })

    }

    fn text(&self, column: i32, limit: usize) -> ShopResult<String> {

        let handle = self.column(column, 3)?;
        // sqlite requires text conversion before requesting its byte count; neither value survives another step.
        let text = unsafe { sqlite3_column_text(handle, column) };
        let size = unsafe { sqlite3_column_bytes(handle, column) };
        let size = usize::try_from(size).map_err(|_| ShopError::State("SQL text length is invalid"))?;
        if text.is_null() || size > limit {
            return Err(ShopError::State("SQL text exceeds its bound or is unavailable"));
        }
        // sqlite owns this non-null UTF-8 buffer of size bytes until the next step/finalize; copy it now.
        let bytes = unsafe { std::slice::from_raw_parts(text, size) };
        String::from_utf8(bytes.to_vec()).map_err(|_| ShopError::State("SQL text is not valid UTF-8"))

    }

    fn column(&self, column: i32, kind: i32) -> ShopResult<*mut SqliteStatement> {

        let handle = self.handle()?;
        // count only needs a live statement; type/value access additionally needs a current row and valid index.
        if !self.row
            || column < 0
            || column >= unsafe { sqlite3_column_count(handle) }
            || unsafe { sqlite3_column_type(handle, column) } != kind
        {
            return Err(ShopError::State("SQL column index or type is invalid"));
        }
        Ok(handle)

    }

    fn finish(mut self) -> ShopResult<()> {

        self.finish_inner()

    }

    fn finish_inner(&mut self) -> ShopResult<()> {

        if let Some(handle) = self.handle.take() {
            // finalize releases the live statement before its borrowed/static input buffers are dropped.
            check_sqlite(unsafe { sqlite3_finalize(handle.as_ptr()) }, "finalize")?;
        }
        Ok(())

    }
}

impl Drop for Statement<'_> {
    fn drop(&mut self) {

        let _ = self.finish_inner();

    }
}

struct Transaction<'a> {
    database: &'a Database,
    active: bool,
}

impl<'a> Transaction<'a> {
    fn begin(database: &'a Database) -> ShopResult<Self> {

        database.execute("BEGIN IMMEDIATE", &[])?;
        Ok(Self { database, active: true })

    }

    fn commit(mut self) -> ShopResult<()> {

        self.database.execute("COMMIT", &[])?;
        self.active = false;
        Ok(())

    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {

        if self.active {
            let _ = self.database.execute("ROLLBACK", &[]);
        }

    }
}

fn check_sqlite(code: i32, operation: &'static str) -> ShopResult<()> {

    if code == 0 {
        Ok(())
    } else {
        Err(ShopError::Sqlite { operation, code })
    }

}

#[cfg(test)]
#[path = "../../tests/unit/shared/avatar_shop.rs"]
mod tests;
