use super::*;

#[cfg(test)]
pub(crate) fn post_parry_spam_ready(
    auto_parry_active: bool,
    ball: &BallTelemetryDto,
    rescue: ClashRescue,
    contact_rescue: bool,
    now: Instant,
) -> bool {

    post_parry_spam_ready_with_tuning(
        auto_parry_active,
        ball,
        rescue,
        contact_rescue,
        now,
        &AutoSpamTuningSettings::default(),
    )

}
