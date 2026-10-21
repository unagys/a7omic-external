use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::Barrier;

struct Fixture {
    directory: PathBuf,
}

impl Fixture {
    fn new() -> Self {

        let directory = std::env::temp_dir().join(format!("a7mc_avatar_shop_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        Self { directory }

    }

    fn open(&self) -> LocalShop {

        LocalShop::open(&self.directory.join("ledger.sqlite3")).unwrap()

    }
}

impl Drop for Fixture {
    fn drop(&mut self) {

        // the exclusive uuid directory contains only this test's sqlite output.
        let _ = fs::remove_dir_all(&self.directory);

    }
}

fn item(kind: ItemKind, id: u64) -> ItemRef {

    ItemRef { kind, id }

}

fn purchase(request: &str, kind: ItemKind, id: u64, price: u64) -> Purchase {

    Purchase {
        request_id: request.into(),
        item: item(kind, id),
        price,
        currency: "Robux".into(),
        contents: Vec::new(),
        metadata: Vec::new(),
    }

}

fn metadata(kind: ItemKind, id: u64, value: Value) -> Metadata {

    Metadata { kind, id, value }

}

fn headless() -> Purchase {

    let mut input = purchase("headless-201", ItemKind::Bundle, 201, 31_000);
    input.contents = [
        134082453,
        134082473,
        134082507,
        134082533,
        134082557,
        131592085,
        15093053680,
        11573370910,
    ]
    .into_iter()
    .map(|id| item(ItemKind::Asset, id))
    .chain([131929448, 23452365716].into_iter().map(|id| item(ItemKind::Outfit, id)))
    .collect();
    // these public fixture values exercise storage, not a Roblox response contract.
    input.metadata = std::iter::once(input.item)
        .chain(input.contents.iter().copied())
        .map(|item| metadata(item.kind, item.id, json!({"id":item.id,"name":"public fixture"})))
        .collect();
    input

}

fn avatar() -> Value {

    json!({"assets":[{"id":42,"assetType":{"id":41,"name":"Hair"},"meta":{"version":1,"order":13,"puffiness":0.25}}],
        "scales":{"height":1.0,"width":0.7,"depth":1.0,"head":0.95,"proportion":0.0,"bodyType":1.0}})

}

#[test]
fn headless_purchase_avatar_and_all_public_models_persist_after_reopen() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    assert_eq!(shop.balance().unwrap(), initial_balance);
    let input = headless();
    let receipt = shop.purchase(&input).unwrap();
    assert!(receipt.local_only);
    assert_eq!(receipt.price, 31_000);
    assert_eq!(receipt.charged, 31_000);
    assert_eq!(receipt.balance_after, 8_969_000);
    assert_eq!(receipt.acquired.len(), 11);
    assert_eq!(shop.owned(Some(ItemKind::Asset)).unwrap().len(), 8);
    assert_eq!(shop.owned(Some(ItemKind::Outfit)).unwrap().len(), 2);
    shop.save_avatar(&avatar()).unwrap();
    let before = shop.read_metadata().unwrap();
    shop.close().unwrap();
    let shop = fixture.open();
    assert_eq!(shop.balance().unwrap(), 8_969_000);
    assert_eq!(shop.owned(None).unwrap().len(), 11);
    assert_eq!(shop.receipt(&input.request_id).unwrap(), Some(receipt));
    assert_eq!(shop.read_avatar().unwrap(), Some(avatar()));
    assert_eq!(shop.read_metadata().unwrap(), before);
    shop.close().unwrap();

}

#[test]
fn retries_and_duplicate_roots_do_not_debit_or_grant_new_contents() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let input = headless();
    let receipt = shop.purchase(&input).unwrap();
    assert_eq!(shop.purchase(&input).unwrap(), receipt);
    let mut duplicate = input.clone();
    duplicate.request_id = "new-operation".into();
    duplicate.contents.push(item(ItemKind::Asset, 99));
    duplicate.metadata.push(metadata(ItemKind::Asset, 99, json!({"name":"must not grant"})));
    let second = shop.purchase(&duplicate).unwrap();
    assert_eq!(second.charged, 0);
    assert_eq!(second.status, PurchaseStatus::AlreadyOwned);
    assert!(second.acquired.is_empty());
    assert!(!shop.owns(&item(ItemKind::Asset, 99)).unwrap());
    assert_eq!(shop.balance().unwrap(), 8_969_000);
    assert_eq!(shop.read_metadata().unwrap().len(), 11);
    duplicate.request_id = input.request_id;
    assert!(matches!(shop.purchase(&duplicate), Err(ShopError::IdempotencyConflict)));
    assert_eq!(shop.owned(None).unwrap().len(), 11);

}

#[test]
fn insufficient_balance_leaves_no_receipt_or_partial_ownership() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    shop.purchase(&purchase("spend", ItemKind::Asset, 1, initial_balance - 1)).unwrap();
    assert!(matches!(shop.purchase(&purchase("too-much", ItemKind::Asset, 2, 2)),
        Err(ShopError::InsufficientBalance)));
    assert_eq!(shop.balance().unwrap(), 1);
    assert!(!shop.owns(&item(ItemKind::Asset, 2)).unwrap());
    assert!(shop.receipt("too-much").unwrap().is_none());

}

#[test]
fn invalid_identity_price_currency_operation_and_metadata_leave_wallet_unchanged() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let mut invalid = Vec::new();
    for id in [0, max_integer + 1] {
        invalid.push(purchase("invalid", ItemKind::Asset, id, 17));
    }
    invalid.push(purchase("invalid", ItemKind::Asset, 42, max_integer + 1));
    for currency in ["", "USD", "robux"] {

        let mut input = purchase("invalid", ItemKind::Asset, 42, 17);
        input.currency = currency.into();
        invalid.push(input);

    }
    for request in ["", "not an operation", "cookie=value"] {
        invalid.push(purchase(request, ItemKind::Asset, 42, 17));
    }
    let mut input = purchase("invalid", ItemKind::Asset, 42, 17);
    input.metadata.push(metadata(ItemKind::Asset, 99, json!({})));
    invalid.push(input);
    let mut input = purchase("invalid", ItemKind::Asset, 42, 17);
    input.metadata.push(metadata(ItemKind::Asset, 42, json!([])));
    invalid.push(input);
    for input in invalid {
        assert!(matches!(shop.purchase(&input), Err(ShopError::Invalid(_))));
    }
    assert!(serde_json::from_value::<ItemRef>(json!({"kind":"Asset","id":true})).is_err());
    assert_eq!(shop.balance().unwrap(), initial_balance);
    assert!(shop.owned(None).unwrap().is_empty());
    assert!(shop.read_metadata().unwrap().is_empty());

}

#[test]
fn metadata_failure_rolls_back_debit_receipt_ownership_and_prior_inserts() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let original = avatar();
    shop.save_avatar(&original).unwrap();
    shop.lock()
        .unwrap()
        .execute(
            "CREATE TRIGGER fail_metadata BEFORE INSERT ON local_metadata WHEN NEW.item_id = 201 \
         BEGIN SELECT RAISE(ABORT, 'injected metadata failure'); END",
            &[],
        )
        .unwrap();
    assert!(matches!(shop.purchase(&headless()), Err(ShopError::Sqlite { .. })));
    assert_eq!(shop.balance().unwrap(), initial_balance);
    assert!(shop.owned(None).unwrap().is_empty());
    assert!(shop.read_metadata().unwrap().is_empty());
    assert!(shop.receipt("headless-201").unwrap().is_none());
    assert_eq!(shop.lock().unwrap().integer("SELECT COUNT(*) FROM local_transactions", &[]).unwrap(), 0);
    assert_eq!(shop.read_avatar().unwrap(), Some(original));

}

#[test]
fn metadata_retry_enriches_owned_items_and_failed_update_restores_original_cache() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let mut input = purchase("enrich", ItemKind::Bundle, 201, 31_000);
    input.contents.push(item(ItemKind::Asset, 42));
    let receipt = shop.purchase(&input).unwrap();
    input.metadata = vec![metadata(ItemKind::Bundle, 201, json!({"name":"bundle"})),
        metadata(ItemKind::Asset, 42, json!({"name":"asset"}))];
    assert_eq!(shop.purchase(&input).unwrap(), receipt);
    assert_eq!(shop.read_metadata().unwrap().len(), 2);
    let before = shop.read_metadata().unwrap();
    shop.lock()
        .unwrap()
        .execute(
            "CREATE TRIGGER fail_update BEFORE UPDATE ON local_metadata WHEN NEW.item_id = 201 \
         BEGIN SELECT RAISE(ABORT, 'injected metadata update failure'); END",
            &[],
        )
        .unwrap();
    input.metadata = vec![metadata(ItemKind::Asset, 42, json!({"name":"new asset"})),
        metadata(ItemKind::Bundle, 201, json!({"name":"new bundle"}))];
    assert!(matches!(shop.purchase(&input), Err(ShopError::Sqlite { .. })));
    assert_eq!(shop.read_metadata().unwrap(), before);
    assert_eq!(shop.receipt("enrich").unwrap(), Some(receipt));
    assert_eq!(shop.balance().unwrap(), 8_969_000);
    assert!(!shop.save_metadata(&metadata(ItemKind::Asset, 99, json!({"id":99}))).unwrap());
    assert!(!shop.owns(&item(ItemKind::Asset, 99)).unwrap());

}

#[test]
fn python_v1_schema_migration_keeps_existing_receipt_and_compatible_retry_fingerprint() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let receipt = json!({"localOnly":true,"transactionId":"11111111-1111-4111-8111-111111111111",
        "requestKey":"324baaff02530412ff751afdeb3b7f313686af41444fe051da48d145ef4dfe44",
        "status":"purchased","item":{"kind":"Asset","id":42},"currency":"Robux","price":17,"charged":17,
        "balanceBefore":9000000,"balanceAfter":8999983,"acquired":[{"kind":"Asset","id":42}]});
    let text = serde_json::to_string(&receipt).unwrap();
    let original_avatar = avatar();
    shop.save_avatar(&original_avatar).unwrap();
    {

        let database = shop.lock().unwrap();
        database.execute("DROP TABLE local_metadata", &[]).unwrap();
        database.execute("DROP TABLE local_topups", &[]).unwrap();
        database.execute("PRAGMA user_version = 1", &[]).unwrap();
        database
            .execute(
                "INSERT INTO local_transactions(transaction_id, request_key, fingerprint, receipt) VALUES (?, ?, ?, ?)",
                &[
                    Param::Text("11111111-1111-4111-8111-111111111111"),
                    Param::Text("324baaff02530412ff751afdeb3b7f313686af41444fe051da48d145ef4dfe44"),
                    Param::Text("afc6f867fe34141986ec5f54cb97585815b5bcf73bb12075a8557ba7699568d7"),
                    Param::Text(&text),
                ],
            )
            .unwrap();
        database.execute("UPDATE local_wallet SET balance = 8999983 WHERE id = 1", &[]).unwrap();
        database
            .execute(
                "INSERT INTO local_owned(kind, item_id, transaction_id) VALUES ('Asset', 42, ?)",
                &[Param::Text("11111111-1111-4111-8111-111111111111")],
            )
            .unwrap();

    }
    shop.close().unwrap();
    let shop = fixture.open();
    let replay = shop.purchase(&purchase("python-compatible", ItemKind::Asset, 42, 17)).unwrap();
    assert_eq!(serde_json::to_value(replay).unwrap(), receipt);
    assert_eq!(shop.balance().unwrap(), initial_balance - 17);
    assert_eq!(shop.owned(None).unwrap(), vec![item(ItemKind::Asset, 42)]);
    assert_eq!(shop.read_avatar().unwrap(), Some(original_avatar));
    let database = shop.lock().unwrap();
    assert_eq!(database.integer("PRAGMA user_version", &[]).unwrap(), 3);
    assert_eq!(database.integer("SELECT COUNT(*) FROM local_transactions", &[]).unwrap(), 1);
    assert_eq!(database.optional_text("SELECT receipt FROM local_transactions", &[], max_json).unwrap(), Some(text));

}

#[test]
fn invalid_avatar_metadata_depth_size_and_batch_do_not_replace_persisted_state() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let valid = avatar();
    shop.save_avatar(&valid).unwrap();
    let mut duplicate = valid.clone();
    duplicate["assets"] = json!([{"id":42},{"id":42}]);
    let mut negative = valid.clone();
    negative["scales"]["height"] = json!(-1);
    let mut unknown = valid.clone();
    unknown["headers"] = json!({});
    for value in [duplicate, negative, unknown] {
        assert!(matches!(shop.save_avatar(&value), Err(ShopError::Invalid(_))));
    }
    let mut deep = json!({});
    for _ in 0..33 {
        deep = json!({"child":deep});
    }
    for value in [
        deep,
        json!({"nodes":vec![Value::Null;65_536]}),
        json!({"blob":"x".repeat(max_json)}),
    ] {

        let mut input = purchase("invalid-metadata", ItemKind::Asset, 42, 17);
        input.metadata.push(metadata(ItemKind::Asset, 42, value));
        assert!(matches!(shop.purchase(&input), Err(ShopError::Invalid(_))));

    }
    let mut input = purchase("batch", ItemKind::Asset, 1, 17);
    input.contents = (2..10).map(|id| item(ItemKind::Asset, id)).collect();
    input.metadata = (1..10).map(|id| metadata(ItemKind::Asset, id, json!({"blob":"x".repeat(max_json-11)}))).collect();
    assert!(matches!(shop.purchase(&input), Err(ShopError::Invalid(_))));
    assert_eq!(shop.balance().unwrap(), initial_balance);
    assert!(shop.owned(None).unwrap().is_empty());
    assert!(shop.read_metadata().unwrap().is_empty());
    assert_eq!(shop.read_avatar().unwrap(), Some(valid));

}

#[test]
fn metadata_unicode_and_sql_looking_text_round_trip_without_executing() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let mut input = purchase("unicode", ItemKind::Asset, 42, 0);
    let value = json!({"name":"衣装\u{0}'); DROP TABLE local_wallet; --","data":[true,null,0.25]});
    input.metadata.push(metadata(ItemKind::Asset, 42, value.clone()));
    shop.purchase(&input).unwrap();
    assert_eq!(shop.read_metadata().unwrap(), vec![metadata(ItemKind::Asset, 42, value)]);
    assert_eq!(shop.balance().unwrap(), initial_balance);

}

#[test]
fn actual_metadata_row_cap_rolls_back_purchase_and_allows_replacement() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    for offset in (0..max_metadata_rows).step_by(257) {

        let ids = (1000 + offset)..(1000 + (offset + 257).min(max_metadata_rows));
        let mut input = purchase(&format!("rows-{offset}"), ItemKind::Asset, ids.start as u64, 0);
        input.contents = ids.clone().skip(1).map(|id| item(ItemKind::Asset, id as u64)).collect();
        input.metadata = ids.map(|id| metadata(ItemKind::Asset, id as u64, json!({"id":id}))).collect();
        shop.purchase(&input).unwrap();

    }
    assert_eq!(shop.read_metadata().unwrap().len(), 4096);
    let mut input = purchase("row-overflow", ItemKind::Asset, 9000000, 7);
    input.metadata.push(metadata(ItemKind::Asset, 9000000, json!({"id":9000000})));
    assert!(matches!(shop.purchase(&input), Err(ShopError::Invalid(_))));
    assert!(!shop.owns(&input.item).unwrap());
    assert!(shop.receipt(&input.request_id).unwrap().is_none());
    assert_eq!(shop.balance().unwrap(), initial_balance);
    assert!(shop.save_metadata(&metadata(ItemKind::Asset, 1000, json!({"name":"updated"}))).unwrap());
    assert_eq!(shop.read_metadata().unwrap().len(), 4096);

}

#[test]
fn actual_metadata_byte_cap_rolls_back_late_save_and_purchase_then_reclaims_space() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    shop.purchase(&purchase("late-owned", ItemKind::Asset, 17, 0)).unwrap();
    for id in 1..17 {

        let mut input = purchase(&format!("bytes-{id}"), ItemKind::Asset, id, 0);
        input.metadata.push(metadata(ItemKind::Asset, id, json!({"blob":"x".repeat(max_json-11)})));
        shop.purchase(&input).unwrap();

    }
    assert_eq!(shop.lock().unwrap().integer("SELECT SUM(byte_count) FROM local_metadata", &[]).unwrap(),
        max_metadata_bytes as i64);
    assert!(matches!(shop.save_metadata(&metadata(ItemKind::Asset, 17, json!({"id":17}))), Err(ShopError::Invalid(_))));
    let mut input = purchase("byte-overflow", ItemKind::Asset, 18, 7);
    input.metadata.push(metadata(ItemKind::Asset, 18, json!({"id":18})));
    assert!(matches!(shop.purchase(&input), Err(ShopError::Invalid(_))));
    assert!(!shop.owns(&input.item).unwrap());
    assert!(shop.receipt(&input.request_id).unwrap().is_none());
    assert_eq!(shop.balance().unwrap(), initial_balance);
    assert!(shop.save_metadata(&metadata(ItemKind::Asset, 1, json!({"id":1}))).unwrap());
    assert!(shop.save_metadata(&metadata(ItemKind::Asset, 17, json!({"id":17}))).unwrap());
    shop.purchase(&input).unwrap();
    assert_eq!(shop.balance().unwrap(), initial_balance - 7);

}

#[test]
fn concurrent_connections_purchase_once() {

    let fixture = Fixture::new();
    let first = fixture.open();
    let second = fixture.open();
    let barrier = Barrier::new(2);
    let charged = std::thread::scope(|scope| {

        let left = scope.spawn(|| {

            barrier.wait();
            first.purchase(&purchase("parallel-a", ItemKind::Asset, 77, 12)).unwrap().charged

        });
        let right = scope.spawn(|| {

            barrier.wait();
            second.purchase(&purchase("parallel-b", ItemKind::Asset, 77, 12)).unwrap().charged

        });
        left.join().unwrap() + right.join().unwrap()

    });
    assert_eq!(charged, 12);
    assert_eq!(first.balance().unwrap(), initial_balance - 12);
    assert_eq!(first.owned(None).unwrap(), vec![item(ItemKind::Asset, 77)]);

}

#[test]
fn sqlite_columns_reject_missing_rows_invalid_indices_and_wrong_types() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let database = shop.lock().unwrap();
    let mut statement = database.prepare("SELECT 1").unwrap();
    assert!(matches!(statement.integer(0), Err(ShopError::State(_))));
    assert!(statement.step().unwrap());
    assert!(matches!(statement.integer(-1), Err(ShopError::State(_))));
    assert!(matches!(statement.integer(1), Err(ShopError::State(_))));
    assert!(matches!(statement.text(0, 16), Err(ShopError::State(_))));
    assert_eq!(statement.integer(0).unwrap(), 1);
    statement.finish().unwrap();

}

#[test]
fn v3_open_preserves_topup_table_wallet_and_uninterpreted_receipts() {

    let fixture = Fixture::new();
    let shop = fixture.open();
    let receipt = r#"{"localOnly":true,"simulation":true,"status":"Complete","balanceAfter":9000011}"#;
    {

        let database = shop.lock().unwrap();
        database
            .execute(
                "INSERT INTO local_topups(transaction_id, request_key, fingerprint, receipt) VALUES (?, ?, ?, ?)",
                &[
                    Param::Text("22222222-2222-4222-8222-222222222222"),
                    Param::Text(&request_key("topup-fixture").unwrap()),
                    Param::Text("retained-topup-fingerprint"),
                    Param::Text(receipt),
                ],
            )
            .unwrap();
        database.execute("UPDATE local_wallet SET balance = 9000011 WHERE id = 1", &[]).unwrap();

    }
    shop.close().unwrap();
    let shop = fixture.open();
    assert_eq!(shop.balance().unwrap(), initial_balance + 11);
    let result = shop.purchase(&purchase("after-topup", ItemKind::Asset, 42, 1)).unwrap();
    assert_eq!(result.balance_after, initial_balance + 10);
    let database = shop.lock().unwrap();
    assert_eq!(database.integer("PRAGMA user_version", &[]).unwrap(), 3);
    assert_eq!(database.integer("SELECT COUNT(*) FROM local_topups", &[]).unwrap(), 1);
    assert_eq!(database.optional_text("SELECT receipt FROM local_topups", &[], max_json).unwrap(), Some(receipt.into()));

}
