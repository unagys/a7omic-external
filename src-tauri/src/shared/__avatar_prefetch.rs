use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::{cache_remote, cached_image, image};

static __busy: AtomicBool = AtomicBool::new(false);
static __attempts: LazyLock<Mutex<HashMap<u64, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

struct Request;

impl Drop for Request {
    fn drop(&mut self) {
        __busy.store(false, Ordering::Release);
    }
}

#[derive(Deserialize)]
struct Thumbnails {
    data: Vec<Thumbnail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thumbnail {
    target_id: u64,
    image_url: Option<String>,
}

pub(crate) fn request(user_ids: impl Iterator<Item = u64>) {
    if __busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let job = Request;
    let mut ids = user_ids.filter(|id| *id != 0).take(32).collect::<Vec<_>>();
    ids.sort_unstable();
    ids.dedup();
    let Ok(mut attempts) = __attempts.try_lock() else {
        return;
    };
    attempts.retain(|id, _| ids.contains(id));
    let now = Instant::now();
    ids.retain(|id| {
        cached_image(Some(*id)).is_none()
            && attempts
                .get(id)
                .is_none_or(|last| now.duration_since(*last) >= Duration::from_secs(30))
    });
    for id in &ids {
        attempts.insert(*id, now);
    }
    drop(attempts);
    if ids.is_empty() {
        return;
    }

    // one asset job, no disk or network work on presentation threads.
    tauri::async_runtime::spawn(async move {
        let _job = job;
        let Ok(ids) = tauri::async_runtime::spawn_blocking(move || {
            ids.into_iter()
                .filter(|id| image(Some(*id)).is_none())
                .collect::<Vec<_>>()
        })
        .await
        else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
        else {
            return;
        };
        let users = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let url = format!(
            "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={users}&size=150x150&format=Png&isCircular=false"
        );
        let Ok(response) = client.get(url).send().await else {
            return;
        };
        let Ok(response) = response.error_for_status() else {
            return;
        };
        let Ok(response) = response.json::<Thumbnails>().await else {
            return;
        };
        for thumbnail in response.data {
            if ids.contains(&thumbnail.target_id)
                && let Some(url) = thumbnail.image_url
            {
                cache_remote(client.clone(), thumbnail.target_id, url).await;
            }
        }
    });
}
