use crate::app::notifications::{
    __notification_max_duration_ms, __notification_min_duration_ms, NotificationKind,
    NotificationReceiptStatus, TestNotificationDto, show_notice,
};

use super::*;

const __notification_text_limit: usize = 160;
const __notification_title_limit: usize = 80;

pub(super) fn install_notification(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    globals.set(
        "notify",
        lua.create_function(
            move |_, (message, title, duration): (String, String, f64)| {
                notify(&host, message, title, duration)
            },
        )?,
    )
}

fn notify(host: &LuaVmHost, message: String, title: String, duration: f64) -> mlua::Result<()> {
    host.check()?;
    let message = bounded_text(message, __notification_text_limit, "notification message")?;
    let title = bounded_text(title, __notification_title_limit, "notification title")?;
    let duration_ms = duration_ms(duration)?;
    let app = host
        .target
        .app
        .as_ref()
        .ok_or_else(|| lua_error("A7OMIC notification host is unavailable"))?;
    let receipt = show_notice(
        app,
        TestNotificationDto {
            title,
            description: message,
            kind: NotificationKind::Info,
            duration_ms: Some(duration_ms),
        },
    )
    .map_err(lua_error)?;
    if receipt.status != NotificationReceiptStatus::Submitted {
        return Err(lua_error(format!(
            "A7OMIC notification was not submitted: {}",
            receipt
                .reason
                .map_or_else(
                    || "unknown reason".to_string(),
                    |reason| format!("{reason:?}")
                )
                .to_lowercase()
        )));
    }
    host.check()?;

    Ok(())
}

fn bounded_text(value: String, limit: usize, name: &str) -> mlua::Result<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > limit {
        return Err(lua_error(format!(
            "{name} must contain 1 through {limit} characters"
        )));
    }

    Ok(value.to_string())
}

fn duration_ms(seconds: f64) -> mlua::Result<u64> {
    if !seconds.is_finite() {
        return Err(lua_error("notification duration must be finite"));
    }
    let milliseconds = (seconds * 1_000.0).round();
    if milliseconds < __notification_min_duration_ms as f64
        || milliseconds > __notification_max_duration_ms as f64
    {
        return Err(lua_error(format!(
            "notification duration must be between {} and {} seconds",
            __notification_min_duration_ms as f64 / 1_000.0,
            __notification_max_duration_ms / 1_000
        )));
    }

    Ok(milliseconds as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_arguments_are_bounded_before_submission() {
        assert_eq!(duration_ms(4.5).unwrap(), 4_500);
        assert!(duration_ms(0.0).is_err());
        assert!(duration_ms(60.1).is_err());
        assert!(duration_ms(f64::NAN).is_err());
        assert_eq!(
            bounded_text("  hello  ".to_string(), 5, "message").unwrap(),
            "hello"
        );
        assert!(bounded_text(" ".to_string(), 5, "message").is_err());
    }
}
