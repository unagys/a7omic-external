use super::*;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::Duration;

use serde_json::json;

struct WebhookJob {
    id: u64,
    url: String,
    payload: String,
}

struct WebhookResult {
    id: u64,
    result: Result<(), String>,
}

pub(super) struct WebhookWorker {
    sender: SyncSender<Option<WebhookJob>>,
    results: Receiver<WebhookResult>,
}

impl WebhookWorker {
    pub(super) fn new() -> Self {

        let (sender, jobs) = sync_channel::<Option<WebhookJob>>(16);
        let (results_sender, results) = sync_channel(16);
        let _worker = thread::Builder::new().name("fatomic-ranked-webhook".to_string()).spawn(move || {

            let client = reqwest::blocking::Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(5))
                .build();
            while let Ok(Some(job)) = jobs.recv() {

                let result = client.as_ref().map_err(|error| error.to_string()).and_then(|client| {
                    client
                        .post(&job.url)
                        .header(reqwest::header::CONTENT_TYPE, "application/json")
                        .body(job.payload)
                        .send()
                        .and_then(reqwest::blocking::Response::error_for_status)
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                });
                let _ = results_sender.send(WebhookResult { id: job.id, result });

            }

        });

        Self { sender, results }

    }

    fn queue(&self, job: WebhookJob) -> Result<(), String> {

        match self.sender.try_send(Some(job)) {

            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err("ranked webhook queue is full".to_string()),
            Err(TrySendError::Disconnected(_)) => {
                Err("ranked webhook worker is unavailable".to_string())
            }

        }

    }
}

impl Drop for WebhookWorker {
    fn drop(&mut self) {

        let _ = self.sender.try_send(None);

    }
}

impl RankedTrackerEngine {
    pub(super) fn emit(
        &mut self,
        event: &str,
        players: Vec<String>,
        elo_after: Option<i32>,
        settings: &RankedTrackerSettings,
    ) {

        self.state.last_event = Some(event.to_string());

        if settings.webhook_url.is_empty() {

            self.state.webhook_status = "not_configured".to_string();
            return;

        }

        let id = self.next_event_id;
        self.next_event_id = self.next_event_id.saturating_add(1);
        let delta = self.elo_before.zip(elo_after).map(|(before, after)| after - before);

        let payload = json!({
            "embeds": [{
                "title": event_title(event),
                "color": 5_793_266,
                "fields": [
                    {"name": "Player", "value": self.display_name, "inline": true},
                    {"name": "Elo before", "value": optional_number(self.elo_before), "inline": true},
                    {"name": "Elo after", "value": optional_number(elo_after), "inline": true},
                    {"name": "Elo delta", "value": optional_number(delta), "inline": true},
                    {"name": "Players", "value": serde_json::to_string(&players).unwrap_or_default(), "inline": false}
                ]
            }]
        })
        .to_string();

        match self.worker.queue(WebhookJob { id, url: settings.webhook_url.clone(), payload }) {

            Ok(()) => {

                self.pending_webhook_id = Some(id);
                self.state.webhook_status = "queued".to_string();
                self.state.last_error = None;

            }
            Err(error) => {

                self.state.webhook_status = "failed".to_string();
                self.state.last_error = Some(error);

            }

        }

    }

    pub(super) fn poll_webhook(&mut self) {

        while let Ok(result) = self.worker.results.try_recv() {

            if self.pending_webhook_id != Some(result.id) {
                continue;
            }

            self.pending_webhook_id = None;
            match result.result {

                Ok(()) => {

                    self.state.webhook_status = "delivered".to_string();
                    self.state.last_error = None;

                }
                Err(error) => {

                    self.state.webhook_status = "failed".to_string();
                    self.state.last_error = Some(error);

                }

            }

        }

    }
}

fn event_title(event: &str) -> &'static str {

    match event {

        "lobby_captured" => "Ranked lobby captured",
        "match_started" => "Ranked match started",
        "match_roster_stable" => "Ranked roster stable",
        "match_completed" => "Ranked match completed",
        _ => "Ranked tracker event",

    }

}
