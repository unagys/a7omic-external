use super::*;

#[test]
fn delivery_errors_are_reported_even_when_http_status_is_success() {

    let bytes =
        br#"{"errors":[{"code":401,"message":"Authentication required to access Asset."}],"requestId":"fixture"}"#;
    assert_eq!(delivery(bytes).err(), Some(FetchError::Delivery(401)));
    let contradictory = br#"{"errors":[{"code":403}],"locations":[{"location":"https://t7.rbxcdn.com/asset"}]}"#;
    assert_eq!(delivery(contradictory).err(), Some(FetchError::Delivery(403)));

}

#[test]
fn delivery_requires_one_valid_location() {

    assert!(delivery(br#"{"locations":[{"location":"https://t7.rbxcdn.com/asset"}],"errors":[]}"#).is_ok());
    for bytes in [br#"{}"#.as_slice(), br#"{"locations":[]}"#, br#"{"locations":[{},{}]}"#] {
        assert_eq!(delivery(bytes).err(), Some(FetchError::InvalidResponse));
    }
    assert_eq!(delivery(br#"{"locations":[{"location":"https://foreign.test/asset"}]}"#).err(),
               Some(FetchError::InvalidLocation));

}

#[test]
fn delivery_locations_reject_foreign_hosts_and_ambiguous_authorities() {

    assert!(location("https://t7.rbxcdn.com/abc?token=value").is_ok());
    for value in [
        "http://t7.rbxcdn.com/abc",
        "https://rbxcdn.com.evil.test/abc",
        "https://127.0.0.1/abc",
        "https://user@t7.rbxcdn.com/abc",
        "https://t7.rbxcdn.com:8443/abc",
        "https://t7.rbxcdn.com/abc#fragment",
    ] {
        assert_eq!(location(value).err(), Some(FetchError::InvalidLocation));
    }

}

#[test]
fn invalid_asset_ids_never_open_a_client() {

    for id in [0, max_asset_id + 1] {
        assert_eq!(fetch(id).err(), Some(FetchError::InvalidId));
    }

}

#[test]
#[ignore = "authorized external network capture of four retained Prince dependencies; no Player required"]
fn capture_missing_prince_dependencies() {

    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;

    let root = PathBuf::from(std::env::var_os("A7MC_SWORD_CAPTURE_DIR").expect("Capture directory is required"));
    assert!(root.is_absolute());
    fs::create_dir(&root).unwrap();
    let mut receipt = Vec::new();
    for id in [443853663u64, 443853675, 4537255327, 16288256686] {
        match fetch(id) {

            Ok(asset) => {

                let mut file =
                    OpenOptions::new().write(true).create_new(true).open(root.join(format!("{id}.bin"))).unwrap();
                file.write_all(&asset.bytes).unwrap();
                receipt.push(serde_json::json!({"id":id,"bytes":asset.bytes.len(),"sha256":asset.sha256}));

            }
            Err(error) => receipt.push(serde_json::json!({"id":id,"error":format!("{error:?}")})),

        }
    }
    let receipt = serde_json::to_vec_pretty(&receipt).unwrap();
    let mut file = OpenOptions::new().write(true).create_new(true).open(root.join("receipt.json")).unwrap();
    file.write_all(&receipt).unwrap();
    let results: Vec<serde_json::Value> = serde_json::from_slice(&receipt).unwrap();
    assert_eq!(results.len(), 4);
    assert!(results.iter().all(|result| result.get("error").is_none()), "Dependency fetch failed; see receipt.json");

}
