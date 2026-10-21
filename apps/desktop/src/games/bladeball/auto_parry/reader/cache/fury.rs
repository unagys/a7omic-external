use super::*;

impl ReadCache {
    pub(crate) fn read_slashes_fury_counter(
        &mut self,
        process: &dyn ProcessIo,
        ball: usize,
        character: usize,
        local_player: usize,
        wide_search: bool,
        now: Instant,
    ) -> Option<u8> {

        const base_scan_interval: Duration = Duration::from_millis(40);

        if ball == 0 {

            self.clear_slashes_fury_counter();
            return None;

        }
        let scope = (ball, character, local_player);
        if self.slashes_fury_scope != scope {

            self.clear_slashes_fury_counter();
            self.slashes_fury_scope = scope;
            self.slashes_fury_ball = ball;

        }
        if self.slashes_fury_label.is_none()
            && let Some(reader) = &self.slashes_fury_reader
            && let Some((label, root, parents)) = reader.poll(scope, now)
        {

            self.slashes_fury_label = Some(label);
            self.slashes_fury_label_root = Some(root);
            self.slashes_fury_label_parents = parents;

        }
        if let Some(label) = self.slashes_fury_label {

            // freed labels can retain numeric text or be reused by unrelated gui.
            let attached = || {
                !self.slashes_fury_label_parents.is_empty()
                    && self.slashes_fury_label_parents.iter().all(|(address, parent)| {
                        read_value::<usize>(process, address + offsets::instance::parent())
                            .is_ok_and(|current| current == *parent)
                    })
            };
            let visible = attached()
                && read_value::<u8>(process, label + offsets::gui_object::visible())
                    .ok()
                    .is_some_and(|visible| visible != 0);
            let observed = visible
                .then(|| read_string(process, label + offsets::gui_object::text()).ok())
                .flatten()
                .and_then(|value| parse_slashes_fury_counter(&value))
                .filter(|_| attached());
            if let Some(value) = resolve_fury_counter(self.slashes_fury_counter_value, observed) {

                if self.slashes_fury_counter_value == Some(35) && value < 35 {

                    self.slashes_fury_terminal_seen = false;
                    self.slashes_fury_terminal_at = None;

                }
                self.slashes_fury_counter_value = Some(value);
                if observed == Some(value) {
                    self.slashes_fury_counter_observed_at = Some(now);
                }
                if value >= 35 && !self.slashes_fury_terminal_seen {

                    self.slashes_fury_terminal_at = Some(now);
                    self.slashes_fury_terminal_seen = true;

                }
                if observed.is_none() {

                    self.slashes_fury_label = None;
                    self.slashes_fury_label_root = None;
                    self.slashes_fury_label_parents.clear();
                    self.slashes_fury_scanned_at = Some(now);

                }
                return Some(value);

            }
            self.slashes_fury_label = None;
            self.slashes_fury_label_root = None;
            self.slashes_fury_label_parents.clear();

        }
        let scan_interval = if self.slashes_fury_terminal_seen || !wide_search {
            Duration::from_millis(250)
        } else {
            base_scan_interval
        };
        if self
            .slashes_fury_scanned_at
            .is_some_and(|scanned_at| now.saturating_duration_since(scanned_at) < scan_interval)
        {
            return recent_fury_counter(self.slashes_fury_counter_value, self.slashes_fury_counter_observed_at, now);
        }
        self.slashes_fury_scanned_at = Some(now);

        if let Some(reader) = &self.slashes_fury_reader {
            reader.request(scope, wide_search);
        }
        recent_fury_counter(self.slashes_fury_counter_value, self.slashes_fury_counter_observed_at, now)

    }

    pub(crate) fn clear_slashes_fury_counter(&mut self) {

        self.slashes_fury_ball = 0;
        self.slashes_fury_label = None;
        self.slashes_fury_label_root = None;
        self.slashes_fury_label_parents.clear();
        self.slashes_fury_counter_value = None;
        self.slashes_fury_counter_observed_at = None;
        self.slashes_fury_scope = (0, 0, 0);
        if let Some(reader) = &self.slashes_fury_reader {
            reader.clear();
        }
        self.slashes_fury_scanned_at = None;
        self.slashes_fury_terminal_seen = false;
        self.slashes_fury_terminal_at = None;

    }

    pub(crate) fn fury_release_recent(&self, now: Instant) -> bool {

        self.slashes_fury_terminal_seen
            && self
                .slashes_fury_terminal_at
                .is_some_and(|seen| now.saturating_duration_since(seen) <= Duration::from_secs(2))

    }
}

pub(in crate::games::bladeball::auto_parry::reader) fn fury_counter_candidate(
    label: Instance<'_>,
    root: usize,
    root_score: u16,
    text: &str,
) -> Option<FuryCounterCandidate> {

    let value = parse_slashes_fury_counter(text)?;
    let explicit_total = text.trim().ends_with("/35");
    let mut score = root_score + u16::from(explicit_total) * 300;
    let mut named_context = false;
    let mut billboard = false;
    let mut current = Some(label);

    for _ in 0..6 {

        let Some(instance) = current else {
            break;
        };
        let name = instance.name().unwrap_or_default();
        let class = instance.class().unwrap_or_default();
        if fury_counter_name(&name) {

            named_context = true;
            score = score.saturating_add(180);

        }
        if class == "BillboardGui" {

            billboard = true;
            score = score.saturating_add(120);

        }
        if instance.address == root {
            break;
        }
        current = instance.parent().ok().flatten();

    }

    let strong_context = explicit_total || named_context;
    (strong_context || billboard).then_some(FuryCounterCandidate {
        value,
        score,
        strong_context,
        decisive: fury_counter_is_decisive(explicit_total, named_context, billboard),
    })

}

fn fury_counter_is_decisive(explicit_total: bool, named_context: bool, billboard: bool) -> bool {

    explicit_total || (billboard && named_context)

}

pub(in crate::games::bladeball::auto_parry::reader) fn fury_counter_progressed(
    previous: Option<u8>,
    observed: u8,
    strong_context: bool,
) -> bool {

    strong_context || previous.is_some_and(|previous| observed > previous && observed <= 35)

}

fn fury_counter_name(value: &str) -> bool {

    let normalized = value
        .chars()
        .filter(|value| value.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    ["slash", "fury", "counter", "count", "combo"].iter().any(|token| normalized.contains(token))

}

fn resolve_fury_counter(previous: Option<u8>, observed: Option<u8>) -> Option<u8> {

    match (previous, observed) {

        (Some(previous), Some(observed)) if previous < 35 && observed < previous => Some(previous),
        (Some(35), Some(observed)) => Some(observed),
        (_, Some(observed)) => Some(observed),
        (Some(previous), None) if previous >= 32 => Some(35),
        _ => None,

    }

}

fn recent_fury_counter(previous: Option<u8>, observed_at: Option<Instant>, now: Instant) -> Option<u8> {

    const counter_recovery_age: Duration = Duration::from_millis(150);

    match previous {

        Some(value)
            if observed_at.is_some_and(|observed| {
            now.saturating_duration_since(observed) <= counter_recovery_age
        }) =>
        {
            Some(if value >= 32 { 35 } else { value })
        }
        _ => None,

    }

}

pub(crate) fn parse_slashes_fury_counter(value: &str) -> Option<u8> {

    let value = value.trim();
    let counter = value
        .strip_suffix("/35")
        .or_else(|| value.strip_suffix('x'))
        .or_else(|| value.strip_suffix('X'))
        .unwrap_or(value)
        .trim();
    (!counter.is_empty() && counter.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| counter.parse::<u8>().ok())
        .flatten()
        .filter(|value| *value <= 35)

}

#[cfg(test)]
#[path = "../../../../../../tests/unit/games/bladeball/auto_parry/reader/cache/inline_tests.rs"]
mod tests;
