#![allow(non_upper_case_globals)]

use std::path::PathBuf;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use p256::elliptic_curve::rand_core::{OsRng, RngCore};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

#[cfg(debug_assertions)]
const web_bridge_port: u16 = 1112;
#[cfg(not(debug_assertions))]
const web_bridge_port: u16 = 1111;

#[derive(Clone)]
struct WebBridgeState {
    app: tauri::AppHandle,
    token: String,
}

#[derive(Serialize)]
struct BridgeHealth {
    mode: &'static str,
    port: u16,
    token: String,
}

mod args;
mod avatar;
mod dispatch;
use dispatch::invoke;

pub(crate) fn start_web_bridge(app: tauri::AppHandle) -> Result<(), String> {

    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let state = WebBridgeState {
        app,
        token: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes),
    };

    let router = Router::new()
        .route("/", get(root))
        .route("/api/health", get(health))
        .route("/api/invoke/{command}", post(invoke))
        .route("/logs", get(logs))
        .route("/logs.txt", get(logs))
        .fallback(get(asset))
        .with_state(state);

    let address = format!("127.0.0.1:{web_bridge_port}");
    let listener = tauri::async_runtime::block_on(tokio::net::TcpListener::bind(&address))
        .map_err(|error| format!("web bridge failed to bind {address}: {error}"))?;

    tauri::async_runtime::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            eprintln!("web bridge stopped: {error}");
        }
    });
    Ok(())

}

async fn root() -> Redirect {

    Redirect::temporary("/template")

}

async fn health(State(state): State<WebBridgeState>) -> Json<BridgeHealth> {

    Json(BridgeHealth { mode: "local", port: web_bridge_port, token: state.token })

}

mod http;
use http::{asset, authorize, json_value, logs};
pub(super) use http::{json_result, parse};
