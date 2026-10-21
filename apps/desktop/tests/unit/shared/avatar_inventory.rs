use super::*;
use crate::shared::asset_proxy::{AssetProxy, forward, inspect_host};
use std::sync::{Arc, atomic::AtomicBool};

fn request(method: &str, path: &str, body: Value) -> Request {

    Request {
        method: method.into(),
        path: path.into(),
        headers: Vec::new(),
        body: serde_json::to_vec(&body).unwrap(),
    }

}

fn inventory(first: bool) -> Trace {

    Trace::Inventory(inventory_query(if first {
        "/v1/avatar-inventory"
    } else {
        "/v1/avatar-inventory?pageToken=opaque"
    }))

}

#[test]
fn headless_details_keep_every_value_except_owned_flags() {

    let source: Value = serde_json::from_str(include_str!("fixtures/headless_inventory_an.json")).unwrap();
    assert_eq!(source["id"], 201);
    assert_eq!(source["price"], 31000);
    assert_eq!(source["bundledItems"].as_array().unwrap().len(), 10);
    let mut expected = source.clone();
    expected["owned"] = json!(true);
    for item in expected["bundledItems"].as_array_mut().unwrap() {
        item["owned"] = json!(true);
    }
    let decoded = serde_json::to_vec(&source).unwrap();
    for encoding in ["identity", "gzip", "zstd"] {

        let bytes = match encoding {

            "gzip" => {

                let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                std::io::Write::write_all(&mut encoder, &decoded).unwrap();
                encoder.finish().unwrap()

            }
            "zstd" => zstd::stream::encode_all(decoded.as_slice(), 1).unwrap(),
            _ => decoded.clone(),

        };
        let (output, changed) = Catalog::new(true).rewrite(&bytes, Some(encoding.as_bytes())).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&output).unwrap(), expected);
        assert_eq!(changed, 11);

    }

}

#[test]
fn all_observed_wearable_types_are_kept_in_catalog_pages() {

    // am native avatar rules, including the type whose maxnumber is zero.
    let types = [
        2, 8, 11, 12, 19, 27, 28, 29, 30, 31, 41, 42, 43, 44, 45, 46, 47, 48, 50, 51, 52, 53, 54, 55, 61, 64, 65, 66,
        67, 68, 69, 70, 71, 72, 76, 77, 78, 79, 88, 89, 90,
    ];
    let mut source = json!({"data":[],"nextPageCursor":"opaque+cursor/bytes=","previousPageCursor":null,
        "metadata":{"owned":false,"id":4},"unknown":[true,17,"preserved"]});
    source["data"] = Value::Array(
        types
            .iter()
            .map(|kind| json!({"id":1000+kind,"itemType":"Asset","assetType":kind,
        "owned":false,"price":123,"unknown":{"owned":false}}))
            .collect(),
    );
    let (bytes, changed) = Catalog::new(true).rewrite(&serde_json::to_vec(&source).unwrap(), None).unwrap();
    let mut output: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(changed, types.len());
    for item in output["data"].as_array_mut().unwrap() {

        assert_eq!(item["owned"], true);
        item["owned"] = json!(false);

    }
    assert_eq!(output, source);
    assert_eq!(types.len(), 41);

}

#[test]
fn read_scope_is_exact_and_does_not_forward_wearing_requests() {

    let catalog = Catalog::new(true);
    let body = json!({"items":[{"id":201,"itemType":"Bundle"},{"id":131592085,"itemType":"Asset"}]});
    let mut batch = request("POST", "/v1/catalog/items/details", body.clone());
    batch.headers = [
        "if-none-match",
        "if-modified-since",
        "if-match",
        "if-unmodified-since",
        "range",
        "if-range",
    ]
    .map(|name| (name.into(), b"old".to_vec()))
    .to_vec();
    batch.headers.push(("x-native".into(), b"preserved".to_vec()));
    assert!(read_batch("catalog.roblox.com", &batch));
    assert!(catalog.prepare("catalog.roblox.com", &mut batch).unwrap().is_some());
    assert_eq!(batch.headers, vec![("x-native".into(), b"preserved".to_vec())]);
    assert_eq!(serde_json::from_slice::<Value>(&batch.body).unwrap(), body);
    let mut details = request("GET", "/v1/catalog/items/201/details?opaque=%2f+a&&empty=", Value::Null);
    details.headers = [
        "if-none-match",
        "if-modified-since",
        "if-match",
        "if-unmodified-since",
        "range",
        "if-range",
    ]
    .map(|name| (name.into(), b"old".to_vec()))
    .to_vec();
    assert!(catalog.prepare("catalog.roblox.com", &mut details).unwrap().is_some());
    assert!(details.headers.is_empty());
    assert_eq!(details.path, "/v1/catalog/items/201/details?opaque=%2f+a&&empty=");
    for (host, method, path, body) in [
        ("avatar.roblox.com", "POST", "/v2/avatar/set-wearing-assets", json!({"assetIds":[131592085]})),
        ("catalog.roblox.com", "POST", "/v1/catalog/items/details/", body.clone()),
        ("catalog.roblox.com", "POST", "/v1/catalog/items/details?purchase=1", body.clone()),
        ("catalog.roblox.com", "DELETE", "/v1/catalog/items/details", body.clone()),
        ("catalog.roblox.com", "POST", "/v1/purchases", body.clone()),
        ("catalog.roblox.com", "POST", "/v1/catalog/items/details", json!({"items":[],"unknown":true})),
    ] {

        let mut write = request(method, path, body);
        assert!(catalog.prepare(host, &mut write).is_err());

    }
    assert!(!catalog.inspect("economy.roblox.com"));
    assert!(Catalog::default().prepare("catalog.roblox.com", &mut batch).unwrap().is_none());

}

#[test]
fn response_bounds_and_invalid_bundle_items_fail_before_output() {

    let catalog = Catalog::new(true);
    assert!(catalog.rewrite(&vec![b' ';max_json+1], None).is_err());
    assert!(catalog.rewrite(b"not json", None).is_err());
    assert!(catalog.rewrite(b"{}", Some(b"br")).is_err());
    assert!(catalog.rewrite(br#"{"id":201,"itemType":"Bundle","bundledItems":[{"id":0}]}"#, None).is_err());
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &vec![b' ';max_json+1]).unwrap();
    assert!(catalog.rewrite(&encoder.finish().unwrap(), Some(b"gzip")).is_err());
    assert!(Catalog::default().rewrite(b"{}", None).is_err());

}

#[tokio::test]
async fn explicit_inventory_mode_stops_writes_and_rejects_a_revoked_owner() {

    let alive = Arc::new(AtomicBool::new(true));
    let fence = alive.clone();
    let proxy = AssetProxy::start_inventory(
        2584360064,
        Arc::new(move || {
            if fence.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("revoked".into())
            }
        }),
    )
    .await
    .unwrap();
    assert!(inspect_host(&proxy.shared, "catalog.roblox.com"));
    assert!(inspect_host(&proxy.shared, "avatar.roblox.com"));
    let (mut stream, _peer) = tokio::io::duplex(1024);
    assert!(forward(&mut stream, &proxy.shared, "avatar.roblox.com",
        request("POST", "/v2/avatar/set-wearing-assets", json!({"assetIds":[131592085]}))).await.is_err());
    alive.store(false, Ordering::Release);
    assert!(forward(&mut stream, &proxy.shared, "catalog.roblox.com",
        request("GET", "/v1/catalog/items/201/details", Value::Null)).await.is_err());
    assert_eq!(proxy.shared.catalog.state()["rewrittenResponses"], 0);
    proxy.stop().await.unwrap();

}

fn native_outfit(id: u64, face: bool) -> Value {

    // source fixtures redact strings; these explicit values only test the projection contract.
    let mut value: Value = serde_json::from_str(if face {
        include_str!("fixtures/headless_face_ao.json")
    } else {
        include_str!("fixtures/headless_outfit_ao.json")
    })
    .unwrap();
    value["outfitModel"]["id"] = json!(id.to_string());
    value["outfitModel"]["name"] = json!("native fixture");
    value["outfitModel"]["playerAvatarType"] = json!("R15");
    for (key, color) in [
        ("headColor", "010203"),
        ("torsoColor", "111213"),
        ("leftArmColor", "212223"),
        ("rightArmColor", "313233"),
        ("leftLegColor", "414243"),
        ("rightLegColor", "515253"),
    ] {
        value["outfitModel"]["bodyColors"][key] = json!(color);
    }
    value

}

#[test]
fn inventory_merge_adds_real_body_outfit_without_mixing_head_category() {

    let catalog = Catalog::new(true);
    let source = native_outfit(131929448, false);
    catalog
        .apply(Trace::Outfit(131929448), &serde_json::to_vec(&source).unwrap(), None, &|| Ok(()))
        .unwrap();
    let face = native_outfit(23452365716, true);
    catalog
        .apply(Trace::Outfit(23452365716), &serde_json::to_vec(&face).unwrap(), None, &|| Ok(()))
        .unwrap();
    let original: Value = serde_json::from_str(include_str!("fixtures/inventory_body_ao.json")).unwrap();
    let (bytes, owned) =
        catalog.apply(inventory(true), &serde_json::to_vec(&original).unwrap(), None, &|| Ok(())).unwrap();
    let merged: Value = serde_json::from_slice(&bytes).unwrap();
    let rows = merged["avatarInventoryItems"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(&rows[..2], original["avatarInventoryItems"].as_array().unwrap().as_slice());
    assert_eq!(rows[2]["itemId"], 131929448);
    assert_eq!(rows[2]["itemCategory"], json!({"itemType":2,"itemSubType":1}));
    assert_eq!(rows[2]["outfitDetail"]["assets"], source["outfitModel"]["assets"]);
    assert_eq!(rows[2]["outfitDetail"]["scales"], source["outfitModel"]["scale"]);
    assert_eq!(rows[2]["outfitDetail"]["bodyColor3s"]["headColor3"], "010203");
    assert_eq!(rows[2]["outfitDetail"]["bodyColor3s"]["rightLegColor3"], "515253");
    assert_eq!(merged["nextPageToken"], original["nextPageToken"]);
    assert_eq!(owned, 0);
    let (again, _) = catalog.apply(inventory(true), &bytes, None, &|| Ok(())).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&again).unwrap(), merged);

}

#[test]
fn empty_categories_and_nonterminal_pages_do_not_invent_rows() {

    let catalog = Catalog::new(true);
    catalog
        .apply(Trace::Outfit(131929448), &serde_json::to_vec(&native_outfit(131929448, false)).unwrap(), None, &|| Ok(()))
        .unwrap();
    for original in [json!({"avatarInventoryItems":[],"nextPageToken":null}), {

        let mut value: Value = serde_json::from_str(include_str!("fixtures/inventory_body_ao.json")).unwrap();
        value["nextPageToken"] = json!("opaque+page/token=");
        value

    }] {

        let (bytes, _) =
            catalog.apply(inventory(true), &serde_json::to_vec(&original).unwrap(), None, &|| Ok(())).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), original);

    }

}

#[test]
fn outfit_cache_rejects_revocation_and_invalid_identity_or_color() {

    let catalog = Catalog::new(true);
    let source = native_outfit(131929448, false);
    let checks = AtomicU64::new(0);
    assert!(catalog.apply(Trace::Outfit(131929448), &serde_json::to_vec(&source).unwrap(), None, &|| {
        if checks.fetch_add(1, Ordering::Relaxed) == 0 { Ok(()) } else { Err("revoked".into()) }
    }).is_err());
    assert_eq!(catalog.state()["cachedOutfits"], 0);
    assert!(catalog.apply(Trace::Outfit(131929449), &serde_json::to_vec(&source).unwrap(), None, &|| Ok(())).is_err());
    let mut invalid = source;
    invalid["outfitModel"]["bodyColors"]["headColor"] = json!("unsupported encoding");
    assert!(catalog.apply(Trace::Outfit(131929448), &serde_json::to_vec(&invalid).unwrap(), None, &|| Ok(())).is_err());
    assert_eq!(catalog.state()["cachedOutfits"], 0);

}

#[test]
fn outfit_cache_replaces_existing_entries_and_evicts_oldest() {

    let catalog = Catalog::new(true);
    for id in 1000..1129 {
        catalog
            .apply(Trace::Outfit(id), &serde_json::to_vec(&native_outfit(id, false)).unwrap(), None, &|| Ok(()))
            .unwrap();
    }
    let bytes = catalog.store.lock().unwrap().bytes;
    assert_eq!(catalog.state()["cachedOutfits"], 128);
    assert!(!catalog.store.lock().unwrap().outfits.contains_key(&1000));
    catalog
        .apply(Trace::Outfit(1128), &serde_json::to_vec(&native_outfit(1128, false)).unwrap(), None, &|| Ok(()))
        .unwrap();
    let store = catalog.store.lock().unwrap();
    assert_eq!(store.order.len(), 128);
    assert_eq!(store.bytes, bytes);
    assert_eq!(store.order.back(), Some(&1128));

}

#[test]
fn ambiguous_categories_full_pages_and_cursor_pages_preserve_the_original() {

    let catalog = Catalog::new(true);
    catalog
        .apply(Trace::Outfit(131929448), &serde_json::to_vec(&native_outfit(131929448, false)).unwrap(), None, &|| Ok(()))
        .unwrap();
    let base: Value = serde_json::from_str(include_str!("fixtures/inventory_body_ao.json")).unwrap();
    let mut ambiguous = base.clone();
    let mut duplicate = ambiguous["avatarInventoryItems"][0].clone();
    duplicate["itemCategory"]["itemSubType"] = json!(99);
    ambiguous["avatarInventoryItems"].as_array_mut().unwrap().push(duplicate);
    let mut full = base.clone();
    let padding = max_json - serde_json::to_vec(&full).unwrap().len() - 50;
    full["padding"] = json!("x".repeat(padding));
    for original in [ambiguous, full] {

        let (bytes, _) =
            catalog.apply(inventory(true), &serde_json::to_vec(&original).unwrap(), None, &|| Ok(())).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), original);

    }
    let (bytes, _) = catalog.apply(inventory(false), &serde_json::to_vec(&base).unwrap(), None, &|| Ok(())).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), base);
    assert!(first_page("/v1/avatar-inventory?itemCategories=%5B1%5D&limit=50"));
    assert!(first_page("/v1/avatar-inventory?itemCategories[0].itemType=2&itemCategories[0].itemSubType=1&pageLimit=50&sortOption=1"));
    assert!(!first_page("/v1/avatar-inventory?itemCategories[0].itemType=2&pageLimit=50&pageToken=next"));
    assert!(!category_key("itemCategories[0].offset"));
    assert!(!category_key("itemCategories[1000].itemType"));
    assert!(!first_page("/v1/avatar-inventory?itemCategories=%5B1%5D&pageToken=opaque"));
    assert!(!first_page("/v1/avatar-inventory?unknownOffset=50"));

}

fn asset_page(kind: u64, id: u64) -> Value {

    // aq rows use exactly these five fields for inventory itemtype 1.
    json!({"avatarInventoryItems":[{"acquisitionTime":"native-time","availabilityStatus":"native-status",
        "itemCategory":{"itemType":1,"itemSubType":kind},"itemId":id,"itemName":"native-name"}],"nextPageToken":null})

}

fn inventory_page(catalog: &Catalog, target: &str, source: &Value) -> Value {

    let (bytes, _) = catalog
        .apply(Trace::Inventory(inventory_query(target)), &serde_json::to_vec(source).unwrap(), None, &|| Ok(()))
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()

}

#[test]
fn asset_rows_use_native_labels_and_fill_only_the_requested_empty_categories() {

    let catalog = Catalog::new(true);
    let bundle: Value = serde_json::from_str(include_str!("fixtures/headless_inventory_an.json")).unwrap();
    catalog.apply(Trace::Catalog, &serde_json::to_vec(&bundle).unwrap(), None, &|| Ok(())).unwrap();
    assert_eq!(catalog.state()["cachedAssets"], 8);
    assert!(!catalog.store.lock().unwrap().assets.contains_key(&201));
    assert!(!catalog.store.lock().unwrap().assets.contains_key(&131929448));
    assert!(!catalog.store.lock().unwrap().assets.contains_key(&23452365716));
    let page = json!({"data":[{"id":801,"itemType":"Asset","assetType":2,"name":"shirt"},
        {"id":802,"itemType":"Asset","assetType":65,"name":"layered shirt"},
        {"id":803,"itemType":"Asset","assetType":64,"name":"layered t-shirt"},
        {"id":804,"itemType":"Asset","assetType":68,"name":"layered sweater"}]});
    catalog.apply(Trace::Catalog, &serde_json::to_vec(&page).unwrap(), None, &|| Ok(())).unwrap();
    inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=41&pageLimit=25",
        &asset_page(41, 62234425),
    );
    let empty = json!({"avatarInventoryItems":[],"nextPageToken":null});
    let layered = inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=65&itemCategories[1].itemType=AssetRows&itemCategories[1].itemSubType=64&itemCategories[2].itemType=AssetRows&itemCategories[2].itemSubType=68&pageLimit=25",
        &empty,
    );
    let rows = layered["avatarInventoryItems"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().map(|row| row["itemId"].as_u64().unwrap()).collect::<Vec<_>>(), vec![802,803,804]);
    for row in rows {

        assert_eq!(row["itemCategory"]["itemType"], 1);
        assert_eq!(row["acquisitionTime"], "native-time");
        assert_eq!(row["availabilityStatus"], "native-status");
        assert!(row.get("outfitDetail").is_none());

    }
    let shirts = inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=2&pageLimit=25",
        &empty,
    );
    assert_eq!(shirts["avatarInventoryItems"][0]["itemId"], 801);
    let face = native_outfit(23452365716, true);
    catalog
        .apply(Trace::Outfit(23452365716), &serde_json::to_vec(&face).unwrap(), None, &|| Ok(()))
        .unwrap();
    let mut head = asset_page(2, 11166682528);
    head["avatarInventoryItems"][0]["itemCategory"]["itemType"] = json!(2);
    head["avatarInventoryItems"][0]["outfitDetail"] = outfit(&face, 23452365716).unwrap().detail;
    let heads = inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=OutfitRows&itemCategories[0].itemSubType=2&pageLimit=25",
        &head,
    );
    assert_eq!(heads["avatarInventoryItems"].as_array().unwrap().len(), 2);
    assert_eq!(heads["avatarInventoryItems"][1]["itemId"], 23452365716u64);
    let heads = inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=OutfitRows&itemCategories[0].itemSubType=2&pageLimit=25",
        &empty,
    );
    assert_eq!(heads["avatarInventoryItems"].as_array().unwrap().len(), 1);
    assert_eq!(heads["avatarInventoryItems"][0]["itemId"], 23452365716u64);
    assert_eq!(inventory_page(&catalog, "/v1/avatar-inventory?itemCategories[0].itemType=UnknownRows&itemCategories[0].itemSubType=2&pageLimit=25", &empty), empty);

}

#[test]
fn category_query_rejects_duplicates_missing_pairs_unknown_forms_and_cursors() {

    for query in [
        "itemCategories[0].itemType=AssetRows&itemCategories[0].itemType=OutfitRows&itemCategories[0].itemSubType=2",
        "itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=2&itemCategories[0].itemSubType=41",
        "itemCategories[0].itemType=AssetRows",
        "itemCategories[1].itemType=AssetRows&itemCategories[1].itemSubType=2",
        "itemCategories[100].itemType=AssetRows&itemCategories[100].itemSubType=2",
        "itemCategories[0].itemType=Asset%2520Rows&itemCategories[0].itemSubType=2",
        "itemType=AssetRows&itemSubType=2",
        "itemCategories=%5B1%5D",
        "pageLimit=25&limit=25",
        "pageLimit=0",
        "pageToken=opaque",
        "unknownOffset=1",
    ] {
        assert!(!inventory_query(&format!("/v1/avatar-inventory?{query}")).first, "{query}");
    }
    let query = inventory_query(
        "/v1/avatar-inventory?itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=2&pageLimit=25&sortOption=NativeOrder&pageToken=",
    );
    assert!(query.first);
    assert_eq!(query.limit, 25);
    assert_eq!(query.categories, Some(vec![("AssetRows".into(),2)]));

}

#[test]
fn asset_cache_evicts_and_replaces_entries_and_inventory_honors_page_limit() {

    let catalog = Catalog::new(true);
    let source = json!({"data":(1000..5100).map(|id| json!({"id":id,"itemType":"Asset","assetType":41,"name":"hair"})).collect::<Vec<_>>()});
    catalog.apply(Trace::Catalog, &serde_json::to_vec(&source).unwrap(), None, &|| Ok(())).unwrap();
    assert_eq!(catalog.state()["cachedAssets"], 4096);
    assert!(!catalog.store.lock().unwrap().assets.contains_key(&1003));
    assert!(catalog.store.lock().unwrap().assets.contains_key(&1004));
    let bytes = catalog.store.lock().unwrap().asset_bytes;
    let source = json!({"id":5099,"itemType":"Asset","assetType":41,"name":"hair"});
    catalog.apply(Trace::Catalog, &serde_json::to_vec(&source).unwrap(), None, &|| Ok(())).unwrap();
    assert_eq!(catalog.store.lock().unwrap().asset_bytes, bytes);
    assert_eq!(catalog.store.lock().unwrap().asset_order.len(), 4096);
    let original = asset_page(41, 62234425);
    let page = inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=AssetRows&itemCategories[0].itemSubType=41&pageLimit=2",
        &original,
    );
    assert_eq!(page["avatarInventoryItems"].as_array().unwrap().len(), 2);
    assert_eq!(page["avatarInventoryItems"][0], original["avatarInventoryItems"][0]);
    let invalid =
        json!({"id":201,"itemType":"Bundle","bundledItems":[{"id":1,"assetType":41,"name":"valid"},{"id":0}]});
    assert!(catalog.apply(Trace::Catalog, &serde_json::to_vec(&invalid).unwrap(), None, &|| Ok(())).is_err());
    assert!(!catalog.store.lock().unwrap().assets.contains_key(&1));

}

#[test]
fn a_conflicting_native_label_stays_unresolved_and_extra_asset_fields_are_not_copied() {

    let catalog = Catalog::new(true);
    let mut source = asset_page(2, 1028595);
    source["avatarInventoryItems"][0]["extraCategoryField"] = json!("not generic");
    inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=Rows&itemCategories[0].itemSubType=2",
        &source,
    );
    assert!(catalog.store.lock().unwrap().templates.is_empty());
    let mut source = asset_page(2, 11166682528);
    source["avatarInventoryItems"][0]["itemCategory"]["itemType"] = json!(2);
    source["avatarInventoryItems"][0]["outfitDetail"] =
        outfit(&native_outfit(23452365716, true), 23452365716).unwrap().detail;
    inventory_page(
        &catalog,
        "/v1/avatar-inventory?itemCategories[0].itemType=Rows&itemCategories[0].itemSubType=2",
        &source,
    );
    assert_eq!(catalog.store.lock().unwrap().labels.get("Rows"), Some(&None));
    let empty = json!({"avatarInventoryItems":[],"nextPageToken":null});
    assert_eq!(inventory_page(&catalog, "/v1/avatar-inventory?itemCategories[0].itemType=Rows&itemCategories[0].itemSubType=2", &empty), empty);

}
