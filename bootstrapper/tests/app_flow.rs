use a7mc_client::release::VerifiedReleasePlan;
use a7omic_bootstrapper::app::{
    BootstrapError, Bootstrapper, LaunchGate, LaunchTarget, Outcome, Phase, PhaseSink,
    ReleaseDecision, ReleaseResolver, ReleaseStore, SelfUpdateGate, SessionGate, SessionStatus,
};
use a7omic_bootstrapper::install::InstalledState;
use std::cell::RefCell;
use std::rc::Rc;
use uuid::Uuid;

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<&'static str>>>);

struct ActiveSession(Trace);

impl SessionGate for ActiveSession {
    fn restore(&mut self) -> Result<SessionStatus, BootstrapError> {
        self.0.0.borrow_mut().push("session");
        Ok(SessionStatus::Active)
    }
}

struct SignedOutSession(Trace);

impl SessionGate for SignedOutSession {
    fn restore(&mut self) -> Result<SessionStatus, BootstrapError> {
        self.0.0.borrow_mut().push("session");
        Ok(SessionStatus::SignInRequired)
    }
}

struct CurrentResolver(Trace);

impl ReleaseResolver for CurrentResolver {
    fn resolve(&mut self, _installed: &InstalledState) -> Result<ReleaseDecision, BootstrapError> {
        self.0.0.borrow_mut().push("resolve");
        Ok(ReleaseDecision::Current)
    }
}

struct PanicResolver;

impl ReleaseResolver for PanicResolver {
    fn resolve(&mut self, _installed: &InstalledState) -> Result<ReleaseDecision, BootstrapError> {
        panic!("release resolution must not run before authentication")
    }
}

struct CurrentStore {
    trace: Trace,
    target: LaunchTarget,
}

impl ReleaseStore for CurrentStore {
    fn recover(&mut self) -> Result<InstalledState, BootstrapError> {
        self.trace.0.borrow_mut().push("recover");
        Ok(InstalledState::default())
    }

    fn current_target(&self, _installed: &InstalledState) -> Result<LaunchTarget, BootstrapError> {
        Ok(self.target.clone())
    }

    fn install(&mut self, _plan: &VerifiedReleasePlan) -> Result<LaunchTarget, BootstrapError> {
        panic!("current release must not install")
    }

    fn mark_ready(&mut self, _target: &LaunchTarget) -> Result<(), BootstrapError> {
        self.trace.0.borrow_mut().push("ready");
        Ok(())
    }

    fn rollback(&mut self, _failed: &LaunchTarget) -> Result<Option<LaunchTarget>, BootstrapError> {
        Ok(None)
    }
}

struct PanicStore;

impl ReleaseStore for PanicStore {
    fn recover(&mut self) -> Result<InstalledState, BootstrapError> {
        Ok(InstalledState::default())
    }

    fn current_target(&self, _installed: &InstalledState) -> Result<LaunchTarget, BootstrapError> {
        panic!("launch target must not resolve before authentication")
    }

    fn install(&mut self, _plan: &VerifiedReleasePlan) -> Result<LaunchTarget, BootstrapError> {
        panic!("install must not run before authentication")
    }

    fn mark_ready(&mut self, _target: &LaunchTarget) -> Result<(), BootstrapError> {
        panic!("ready must not run before authentication")
    }

    fn rollback(&mut self, _failed: &LaunchTarget) -> Result<Option<LaunchTarget>, BootstrapError> {
        panic!("rollback must not run before authentication")
    }
}

struct HealthyLauncher(Trace);

impl LaunchGate for HealthyLauncher {
    fn launch_and_wait(&mut self, target: &LaunchTarget) -> Result<(), BootstrapError> {
        assert_eq!(
            target.release_id().to_string(),
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
        );
        self.0.0.borrow_mut().push("launch");
        Ok(())
    }
}

struct PanicLauncher;

impl LaunchGate for PanicLauncher {
    fn launch_and_wait(&mut self, _target: &LaunchTarget) -> Result<(), BootstrapError> {
        panic!("launch must not run before authentication")
    }
}

struct NoSelfUpdate;

impl SelfUpdateGate for NoSelfUpdate {
    fn prepare_and_restart(&mut self) -> Result<(), BootstrapError> {
        Err(BootstrapError::SelfUpdate)
    }
}

#[derive(Default)]
struct Phases(Vec<Phase>);

impl PhaseSink for Phases {
    fn publish(&mut self, phase: Phase) {
        self.0.push(phase);
    }
}

#[test]
fn active_session_is_required_before_resolve_and_launch() {
    let trace = Trace::default();
    let target = LaunchTarget::new(
        Uuid::parse_str("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa").unwrap(),
        42,
    )
    .unwrap();
    let mut phases = Phases::default();

    let outcome = {
        let mut session = ActiveSession(trace.clone());
        let mut resolver = CurrentResolver(trace.clone());
        let mut store = CurrentStore {
            trace: trace.clone(),
            target,
        };
        let mut launcher = HealthyLauncher(trace.clone());
        let mut self_update = NoSelfUpdate;
        Bootstrapper::new(
            &mut session,
            &mut resolver,
            &mut store,
            &mut launcher,
            &mut self_update,
            &mut phases,
        )
        .run()
        .unwrap()
    };

    assert_eq!(outcome, Outcome::Launched);
    assert_eq!(
        trace.0.borrow().as_slice(),
        ["recover", "session", "resolve", "launch", "ready"]
    );
    assert_eq!(
        phases.0,
        [
            Phase::CheckingSession,
            Phase::CheckingUpdate,
            Phase::Launching,
            Phase::Ready,
        ]
    );
}

#[test]
fn signed_out_state_stops_before_update_or_launch() {
    let trace = Trace::default();
    let mut session = SignedOutSession(trace.clone());
    let mut resolver = PanicResolver;
    let mut store = PanicStore;
    let mut launcher = PanicLauncher;
    let mut self_update = NoSelfUpdate;
    let mut phases = Phases::default();

    let outcome = Bootstrapper::new(
        &mut session,
        &mut resolver,
        &mut store,
        &mut launcher,
        &mut self_update,
        &mut phases,
    )
    .run()
    .unwrap();

    assert_eq!(outcome, Outcome::SignInRequired);
    assert_eq!(trace.0.borrow().as_slice(), ["session"]);
    assert_eq!(phases.0, [Phase::CheckingSession, Phase::SignIn]);
}
