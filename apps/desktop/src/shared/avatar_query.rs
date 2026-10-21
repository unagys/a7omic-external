use super::*;
use std::collections::VecDeque;

type Guard = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;
pub(super) const max_body: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum QueryPhase {
    Observing,
    Target,
    Original,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarQueryState {
    pub(crate) phase: QueryPhase,
    pub(crate) generation: u64,
    pub(crate) source_user_id: Option<u64>,
    target_user_id: u64,
    source_responses: u64,
    target_responses: u64,
    original_responses: u64,
    full_avatar_verified: bool,
}

struct State {
    public: AvatarQueryState,
    candidates: VecDeque<(u64, u64)>,
    source_guard: Option<Guard>,
}

pub(super) struct AvatarQuery {
    state: Mutex<State>,
}

#[derive(Clone, Copy)]
pub(super) struct Trace {
    generation: u64,
    user_id: Option<u64>,
    native_get: bool,
    changed: bool,
    no_store: bool,
    phase: QueryPhase,
}

impl Trace {
    pub(super) fn buffered(self) -> bool {

        self.native_get

    }
}

impl AvatarQuery {
    pub(super) fn new(target_user_id: u64) -> Result<Self, String> {

        if !(1..=9_007_199_254_740_991).contains(&target_user_id) {
            return Err("Avatar query target identity is invalid".into());
        }
        Ok(Self {
            state: Mutex::new(State {
                public: AvatarQueryState {
                    phase: QueryPhase::Observing,
                    generation: 0,
                    source_user_id: None,
                    target_user_id,
                    source_responses: 0,
                    target_responses: 0,
                    original_responses: 0,
                    full_avatar_verified: false,
                },
                candidates: VecDeque::new(),
                source_guard: None,
            }),
        })

    }

    pub(super) fn state(&self) -> Result<AvatarQueryState, String> {

        self.state
            .lock()
            .map(|state| state.public.clone())
            .map_err(|_| "Avatar query state is unavailable".into())

    }

    pub(super) fn source_seen(&self, source_user_id: u64) -> Result<bool, String> {

        self.state
            .lock()
            .map(|state| state.candidates.iter().any(|(user, _)| *user == source_user_id))
            .map_err(|_| "Avatar source observation is unavailable".into())

    }

    pub(super) fn activate(&self) -> Result<AvatarQueryState, String> {

        let (source, guard) = {

            let state = self.state.lock().map_err(|_| "Avatar query source is unavailable")?;
            (
                state.public.source_user_id.ok_or("Avatar source identity is not ready")?,
                state.source_guard.clone().ok_or("Avatar source identity is not ready")?,
            )

        };
        self.arm(source, guard)

    }

    pub(super) fn arm(&self, source_user_id: u64, guard: Guard) -> Result<AvatarQueryState, String> {

        self.check_source()?;
        guard()?;
        let mut state = self.state.lock().map_err(|_| "Avatar query owner is unavailable")?;
        if !(1..=9_007_199_254_740_991).contains(&source_user_id)
            || state.public.source_user_id.is_some_and(|source| source != source_user_id)
            || !state.candidates.iter().any(|(user, _)| *user == source_user_id)
        {
            return Err("Avatar query requires a completed matching native source response".into());
        }
        let generation = state.public.generation.checked_add(1).ok_or("Avatar query generation exhausted")?;
        state.public.source_responses = state.candidates.iter().find(|(user, _)| *user == source_user_id).unwrap().1;
        state.public.source_user_id = Some(source_user_id);
        if state.source_guard.is_none() {
            state.source_guard = Some(guard);
        }
        state.public.generation = generation;
        state.public.phase = QueryPhase::Target;
        Ok(state.public.clone())

    }

    pub(super) fn restore(&self) -> Result<AvatarQueryState, String> {

        self.check_source()?;
        let mut state = self.state.lock().map_err(|_| "Avatar query owner is unavailable")?;
        if state.public.source_user_id.is_none() {
            return Err("Avatar query has no verified source to restore".into());
        }
        state.public.generation = state.public.generation.checked_add(1).ok_or("Avatar query generation exhausted")?;
        state.public.phase = QueryPhase::Original;
        Ok(state.public.clone())

    }

    fn check_source(&self) -> Result<(), String> {

        let guard = self.state.lock().map_err(|_| "Avatar query source is unavailable")?.source_guard.clone();
        if let Some(guard) = guard {
            guard()?;
        }
        Ok(())

    }

    pub(super) fn prepare(&self, host: &str, request: &mut Request) -> Result<Option<Trace>, String> {

        if host != "avatar.roblox.com" {
            return Ok(None);
        }
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return Err("Avatar appearance sessions only forward read requests".into());
        }
        self.check_source()?;
        let state = self.state.lock().map_err(|_| "Avatar query phase is unavailable")?;
        let native_get = request.method == "GET"
            && request.path.split('?').next().is_some_and(|path| path.starts_with("/v2/avatar/avatar-fetch/"));
        let user_id = if native_get { user(&request.path)? } else { None };
        let owned = user_id.is_some() && user_id == state.public.source_user_id;
        let changed = owned && state.public.phase == QueryPhase::Target;
        let no_store = owned && state.public.phase != QueryPhase::Observing;
        if changed {
            rewrite(request, user_id.unwrap(), state.public.target_user_id)?;
        }
        if no_store {

            request.headers.retain(|(name, _)| {
                !matches!(name.as_str(), "if-none-match" | "if-modified-since" | "if-match"
                    | "if-unmodified-since" | "if-range" | "range" | "cache-control")
            });
            request.headers.push(("cache-control".into(), b"no-cache".to_vec()));

        }
        Ok(Some(Trace {
            generation: state.public.generation,
            user_id,
            native_get,
            changed,
            no_store,
            phase: state.public.phase,
        }))

    }

    pub(super) fn check(&self, trace: Trace) -> Result<(), String> {

        self.check_source()?;
        if trace.native_get
            && trace.generation != self.state.lock().map_err(|_| "Avatar query phase is unavailable")?.public.generation
        {
            return Err("Avatar query phase changed before response delivery".into());
        }
        Ok(())

    }

    pub(super) fn finish(&self, trace: Trace, status: u16) -> Result<(), String> {

        self.check(trace)?;
        if !trace.native_get || status != 200 {
            return Ok(());
        }
        let Some(user_id) = trace.user_id else {
            return Ok(());
        };
        let mut state = self.state.lock().map_err(|_| "Avatar query receipt is unavailable")?;
        if trace.generation != state.public.generation {
            return Err("Avatar query phase changed before completion".into());
        }
        match trace.phase {

            QueryPhase::Observing => {
                if let Some((_, count)) = state.candidates.iter_mut().find(|(user, _)| *user == user_id) {
                    *count = count.saturating_add(1);
                } else {

                    if state.candidates.len() >= 32 {
                        state.candidates.pop_front();
                    }
                    state.candidates.push_back((user_id, 1));

                }
            }
            QueryPhase::Target if trace.changed => {
                state.public.target_responses = state.public.target_responses.saturating_add(1);
            }
            QueryPhase::Original if Some(user_id) == state.public.source_user_id => {
                state.public.original_responses = state.public.original_responses.saturating_add(1);
            }
            _ => {}

        }
        Ok(())

    }
}

fn user(path: &str) -> Result<Option<u64>, String> {

    if path.contains('#') {
        return Err("Avatar query refuses a request fragment".into());
    }
    let url = Url::parse(&format!("https://avatar.roblox.com{path}")).map_err(|_| "Avatar query URL is invalid")?;
    let mut users = url.query_pairs().filter(|(key, _)| key.eq_ignore_ascii_case("userId"));
    let user = users.next();
    if users.next().is_some() {
        return Err("Avatar query refuses duplicate user fields".into());
    }
    user.map(|(_, user)| user.parse::<u64>().ok().filter(|value| (1..=9_007_199_254_740_991).contains(value))
        .ok_or_else(|| "Avatar query user identity is invalid".to_string()))
    .transpose()

}

pub(super) fn rewrite(request: &mut Request, source: u64, target: u64) -> Result<(), String> {

    if user(&request.path)? != Some(source) {
        return Err("Avatar query source no longer matches".into());
    }
    let (path, parameters) = request.path.split_once('?').ok_or("Avatar query has no canonical user field")?;
    let source = format!("userId={source}");
    let mut replaced = false;
    let parameters = parameters
        .split('&')
        .map(|field| {
            if field == source {

                replaced = true;
                format!("userId={target}")

            } else {
                field.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("&");
    if !replaced {
        return Err("Avatar query refuses a noncanonical source field".into());
    }
    request.path = format!("{path}?{parameters}");
    Ok(())

}

pub(super) fn response_headers(headers: &mut reqwest::header::HeaderMap, trace: Trace) {

    if trace.no_store {

        headers.remove("etag");
        headers.remove("last-modified");
        headers.insert("cache-control", "no-store".parse().unwrap());

    }

}

#[cfg(test)]
#[path = "../../tests/unit/shared/avatar_query.rs"]
mod tests;
