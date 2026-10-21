use super::*;

impl SlashesFurySpam {
    pub(in super::super) fn limit(&mut self, requested: u32, now: Instant) -> u32 {

        if self.phase != SlashesFuryPhase::Charging {
            return 0;
        }
        if requested == 0 {
            return 0;
        }
        if self.counter.is_some_and(|counter| counter >= slashes_fury_terminal_count) {
            return 0;
        }

        if self.next_input(now).is_some_and(|due| due > now) {
            return 0;
        }

        requested.min(self.burst_limit())

    }

    pub(in super::super) fn burst_limit(&self) -> u32 {

        // missed slots never become extra input pressure on a slower game frame.
        1

    }

    pub(in super::super) fn charging(&self) -> bool {

        self.phase == SlashesFuryPhase::Charging

    }

    pub(in super::super) fn next_input(&self, due: Instant) -> Option<Instant> {

        if !self.charging() || self.counter.is_some_and(|counter| counter >= slashes_fury_terminal_count) {
            return None;
        }
        if self
            .counter
            .is_some_and(|counter| (slashes_fury_tail_count..slashes_fury_terminal_count).contains(&counter))
            && let Some(at) = self.tail_input_at
        {
            return Some(due.max(at + slashes_fury_counter_grace));
        }
        if let Some((counter, at)) = self.input_counter.zip(self.input_at)
            && self.counter.is_some_and(|current| current <= counter)
        {
            return Some(due.max(at + slashes_fury_counter_grace));
        }
        Some(due)

    }

    pub(in super::super) fn start_burst_pulses(&self) -> u32 {

        if self.phase == SlashesFuryPhase::Charging {
            self.start_burst_remaining
        } else {
            0
        }

    }

    pub(in super::super) fn prepare_input(&mut self) {

        // completion can arrive after the game counter has already advanced.
        self.pending_counter = self.counter;

    }

    pub(in super::super) fn record_input(&mut self, completed: u32, now: Instant) {

        if self.phase == SlashesFuryPhase::Charging && completed > 0 {

            self.start_burst_remaining = self.start_burst_remaining.saturating_sub(completed);
            self.input_counter = self.pending_counter;
            self.input_at = Some(now);
            let tail_range = slashes_fury_tail_count..slashes_fury_terminal_count;
            if self.counter.is_some_and(|counter| tail_range.contains(&counter)) {
                self.tail_input_at = Some(now);
            }

        }

    }
}
