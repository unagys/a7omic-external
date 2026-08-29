use super::*;

pub(super) fn authorize(state: &WebBridgeState, headers: &HeaderMap) -> Result<(), Box<Response>> {
    let token = headers
        .get("x-atomic-bridge-token")
        .and_then(|value| value.to_str().ok());
    if token != Some(state.token.as_str()) {
        return Err(Box::new(
            (StatusCode::UNAUTHORIZED, "invalid bridge token").into_response(),
        ));
    }

    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    if origin
        .is_some_and(|value| value != "http://localhost:1111" && value != "http://127.0.0.1:1111")
    {
        return Err(Box::new(
            (StatusCode::FORBIDDEN, "invalid bridge origin").into_response(),
        ));
    }
    Ok(())
}

pub(crate) fn parse<T: DeserializeOwned>(args: Value) -> Result<T, Box<Response>> {
    serde_json::from_value(args).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid command arguments: {error}"),
        )
            .into_response()
            .into()
    })
}

pub(crate) fn json_result<T: Serialize>(result: Result<T, String>) -> Response {
    match result {
        Ok(value) => json_value(value),
        Err(error) => (StatusCode::BAD_REQUEST, error).into_response(),
    }
}

pub(super) fn json_value<T: Serialize>(value: T) -> Response {
    match serde_json::to_value(value) {
        Ok(value) => Json(value).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("response serialization failed: {error}"),
        )
            .into_response(),
    }
}

pub(super) async fn logs() -> Response {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return (StatusCode::NOT_FOUND, "LOCALAPPDATA is unavailable\n").into_response();
    };
    let path = PathBuf::from(root)
        .join("Fatomic")
        .join("diagnostics")
        .join("auto_parry_runtime.log");
    match tokio::fs::read_to_string(path).await {
        Ok(text) => ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
            StatusCode::NOT_FOUND,
            "no runtime log has been written yet\n",
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("runtime log could not be read: {error}\n"),
        )
            .into_response(),
    }
}

pub(super) async fn asset(State(state): State<WebBridgeState>, uri: Uri) -> Response {
    let requested = uri.path().trim_start_matches('/');
    let path = match requested {
        "" | "app" | "template" => "index.html",
        value => value,
    };
    let Some(asset) = state.app.asset_resolver().get(path.to_string()) else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let content_type = asset.mime_type.clone();
    ([(header::CONTENT_TYPE, content_type)], asset.bytes).into_response()
}
