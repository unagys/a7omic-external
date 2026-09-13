use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Deserialize;

use crate::services::players::PlayerSnapshot;
use crate::shared::latest_slot::LatestSlot;
use crate::shared::time::unix_ms;

#[derive(Clone, Debug, Default)]
pub(crate) struct FriendSnapshot {
    user_ids: Arc<HashSet<u64>>,
    user_names: Arc<HashSet<String>>,
    updated_at_ms: u64,
}

impl FriendSnapshot {
    pub(crate) fn matches(&self, player: &PlayerSnapshot) -> bool {
        if player
            .user_id
            .is_some_and(|user_id| self.user_ids.contains(&user_id))
        {
            return true;
        }
        player.bot
            && player.control.profile_actor
            && player
                .name
                .strip_suffix("__Bot")
                .map(str::to_ascii_lowercase)
                .is_some_and(|name| self.user_names.contains(&name))
    }

    pub(crate) fn updated_at_ms(&self) -> u64 {
        self.updated_at_ms
    }
}

#[derive(Debug)]
pub(crate) struct FriendScan {
    pub(crate) user_id: u64,
    pub(crate) result: Result<FriendSnapshot, String>,
}

#[derive(Debug, Default)]
struct FriendMailbox {
    request: LatestSlot<u64>,
    result: LatestSlot<FriendScan>,
}

pub(crate) struct FriendWorker {
    mailbox: Arc<FriendMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FriendWorker {
    pub(crate) fn spawn() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(4))
            .build()
            .map_err(|error| format!("friend worker could not create its client: {error}"))?;
        let mailbox = Arc::new(FriendMailbox::default());
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let thread = thread::Builder::new()
            .name("a7omic-friends".to_string())
            .spawn(move || {
                while worker_running.load(Ordering::Acquire) {
                    let Some(user_id) = worker_mailbox.request.wait(Duration::from_millis(100))
                    else {
                        continue;
                    };
                    worker_mailbox.result.publish(FriendScan {
                        user_id,
                        result: fetch_friends(&client, user_id),
                    });
                }
            })
            .map_err(|error| format!("friend worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(crate) fn request(&self, user_id: u64) {
        self.mailbox.request.publish(user_id);
    }

    pub(crate) fn poll(&self) -> Option<FriendScan> {
        self.mailbox.result.take()
    }
}

impl Drop for FriendWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FriendsPage {
    data: Vec<FriendEntry>,
    next_page_cursor: Option<String>,
}

#[derive(Deserialize)]
struct FriendEntry {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct UserPage {
    data: Vec<FriendEntry>,
}

fn resolve_friend_names(
    client: &reqwest::blocking::Client,
    user_ids: &HashSet<u64>,
    user_names: &mut HashSet<String>,
) -> Result<(), String> {
    let mut ids = user_ids.iter().copied().collect::<Vec<_>>();
    ids.sort_unstable();
    for chunk in ids.chunks(100) {
        let page = client
            .post("https://users.roblox.com/v1/users")
            .json(&serde_json::json!({
                "excludeBannedUsers": false,
                "userIds": chunk,
            }))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| format!("friend username request failed: {error}"))?
            .json::<UserPage>()
            .map_err(|error| format!("friend username response is invalid: {error}"))?;
        for user in page.data {
            let name = user.name.trim().to_ascii_lowercase();
            if !name.is_empty() {
                user_names.insert(name);
            }
        }
    }
    Ok(())
}

fn fetch_friends(
    client: &reqwest::blocking::Client,
    user_id: u64,
) -> Result<FriendSnapshot, String> {
    let mut user_ids = HashSet::new();
    let mut user_names = HashSet::new();
    let mut cursor = None;
    for _ in 0..10 {
        let mut url = reqwest::Url::parse(&format!(
            "https://friends.roblox.com/v1/users/{user_id}/friends"
        ))
        .map_err(|error| format!("friend list URL is invalid: {error}"))?;
        url.query_pairs_mut().append_pair("limit", "200");
        if let Some(value) = cursor.as_deref() {
            url.query_pairs_mut().append_pair("cursor", value);
        }
        let page = client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| format!("friend list request failed: {error}"))?
            .json::<FriendsPage>()
            .map_err(|error| format!("friend list response is invalid: {error}"))?;
        for friend in page.data {
            if friend.id != 0 {
                user_ids.insert(friend.id);
            }
            let name = friend.name.trim().to_ascii_lowercase();
            if !name.is_empty() {
                user_names.insert(name);
            }
        }
        cursor = page
            .next_page_cursor
            .filter(|value| !value.trim().is_empty());
        if cursor.is_none() {
            break;
        }
    }
    if cursor.is_some() {
        return Err("friend list exceeded the supported page limit".to_string());
    }
    if user_names.len() < user_ids.len() {
        resolve_friend_names(client, &user_ids, &mut user_names)?;
    }
    Ok(FriendSnapshot {
        user_ids: Arc::new(user_ids),
        user_names: Arc::new(user_names),
        updated_at_ms: unix_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> FriendSnapshot {
        FriendSnapshot {
            user_ids: Arc::new(HashSet::from([20])),
            user_names: Arc::new(HashSet::from(["friendly_name".to_string()])),
            updated_at_ms: 1,
        }
    }

    #[test]
    fn matches_human_friends_by_user_id() {
        let player = PlayerSnapshot {
            user_id: Some(20),
            ..Default::default()
        };

        assert!(snapshot().matches(&player));
    }

    #[test]
    fn matches_hypershot_friend_bots_by_username() {
        let player = PlayerSnapshot {
            name: "Friendly_Name__Bot".to_string(),
            bot: true,
            control: crate::services::players::PlayerControlState {
                profile_actor: true,
                ..Default::default()
            },
            ..Default::default()
        };

        assert!(snapshot().matches(&player));
    }

    #[test]
    fn generic_bots_do_not_borrow_a_human_friend_identity() {
        let player = PlayerSnapshot {
            name: "Friendly_Name__Bot".to_string(),
            bot: true,
            ..Default::default()
        };

        assert!(!snapshot().matches(&player));
    }
}
