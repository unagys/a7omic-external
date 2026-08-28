use a7mc_client::release::VerifiedReleasePlan;
use thiserror::Error;
use uuid::{Uuid, Variant, Version};

use crate::install::InstalledState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    CheckingSession,
    SignIn,
    CheckingUpdate,
    Downloading,
    Verifying,
    Installing,
    UpdatingBootstrapper,
    Launching,
    RollingBack,
    Ready,
}

pub trait PhaseSink {
    fn publish(&mut self, phase: Phase);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Active,
    SignInRequired,
}

pub trait SessionGate {
    fn restore(&mut self) -> Result<SessionStatus, BootstrapError>;
}

pub enum ReleaseDecision {
    Current,
    Update(Box<VerifiedReleasePlan>),
    BootstrapUpdateRequired,
}

pub trait ReleaseResolver {
    fn resolve(&mut self, installed: &InstalledState) -> Result<ReleaseDecision, BootstrapError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchTarget {
    release_id: Uuid,
    release_sequence: u64,
}

impl LaunchTarget {
    pub fn new(release_id: Uuid, release_sequence: u64) -> Result<Self, BootstrapError> {
        if release_sequence == 0
            || release_id.get_variant() != Variant::RFC4122
            || release_id.get_version() != Some(Version::Random)
        {
            return Err(BootstrapError::State);
        }
        Ok(Self {
            release_id,
            release_sequence,
        })
    }

    pub fn from_plan(plan: &VerifiedReleasePlan) -> Self {
        Self {
            release_id: plan.release_id(),
            release_sequence: plan.deployment_sequence(),
        }
    }

    pub fn release_id(&self) -> Uuid {
        self.release_id
    }

    pub fn release_sequence(&self) -> u64 {
        self.release_sequence
    }
}

pub trait ReleaseStore {
    fn recover(&mut self) -> Result<InstalledState, BootstrapError>;

    fn current_target(&self, installed: &InstalledState) -> Result<LaunchTarget, BootstrapError>;

    fn install(&mut self, plan: &VerifiedReleasePlan) -> Result<LaunchTarget, BootstrapError>;

    fn mark_ready(&mut self, target: &LaunchTarget) -> Result<(), BootstrapError>;

    fn rollback(&mut self, failed: &LaunchTarget) -> Result<Option<LaunchTarget>, BootstrapError>;
}

pub trait LaunchGate {
    fn launch_and_wait(&mut self, target: &LaunchTarget) -> Result<(), BootstrapError>;
}

pub trait SelfUpdateGate {
    fn prepare_and_restart(&mut self) -> Result<(), BootstrapError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    SignInRequired,
    Launched,
    RolledBack,
    Restarting,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum BootstrapError {
    #[error("session verification failed")]
    Session,
    #[error("release resolution failed")]
    Resolve,
    #[error("release install failed")]
    Install,
    #[error("release launch failed")]
    Launch,
    #[error("release rollback failed")]
    Rollback,
    #[error("bootstrapper update failed")]
    SelfUpdate,
    #[error("bootstrapper state is invalid")]
    State,
}

pub struct Bootstrapper<'a> {
    session: &'a mut dyn SessionGate,
    resolver: &'a mut dyn ReleaseResolver,
    store: &'a mut dyn ReleaseStore,
    launcher: &'a mut dyn LaunchGate,
    self_update: &'a mut dyn SelfUpdateGate,
    phases: &'a mut dyn PhaseSink,
}

impl<'a> Bootstrapper<'a> {
    pub fn new(
        session: &'a mut dyn SessionGate,
        resolver: &'a mut dyn ReleaseResolver,
        store: &'a mut dyn ReleaseStore,
        launcher: &'a mut dyn LaunchGate,
        self_update: &'a mut dyn SelfUpdateGate,
        phases: &'a mut dyn PhaseSink,
    ) -> Self {
        Self {
            session,
            resolver,
            store,
            launcher,
            self_update,
            phases,
        }
    }

    pub fn run(&mut self) -> Result<Outcome, BootstrapError> {
        self.phases.publish(Phase::CheckingSession);
        let installed = self.store.recover()?;
        match self.session.restore()? {
            SessionStatus::SignInRequired => {
                self.phases.publish(Phase::SignIn);
                return Ok(Outcome::SignInRequired);
            }
            SessionStatus::Active => {}
        }

        self.phases.publish(Phase::CheckingUpdate);
        let target = match self.resolver.resolve(&installed)? {
            ReleaseDecision::Current => self.store.current_target(&installed)?,
            ReleaseDecision::Update(plan) => self.store.install(&plan)?,
            ReleaseDecision::BootstrapUpdateRequired => {
                self.phases.publish(Phase::UpdatingBootstrapper);
                self.self_update.prepare_and_restart()?;
                return Ok(Outcome::Restarting);
            }
        };

        self.launch(target)
    }

    fn launch(&mut self, target: LaunchTarget) -> Result<Outcome, BootstrapError> {
        self.phases.publish(Phase::Launching);
        if self.launcher.launch_and_wait(&target).is_ok() {
            self.store.mark_ready(&target)?;
            self.phases.publish(Phase::Ready);
            return Ok(Outcome::Launched);
        }

        self.phases.publish(Phase::RollingBack);
        let fallback = self
            .store
            .rollback(&target)?
            .ok_or(BootstrapError::Launch)?;
        self.launcher
            .launch_and_wait(&fallback)
            .map_err(|_| BootstrapError::Rollback)?;
        self.store.mark_ready(&fallback)?;
        self.phases.publish(Phase::Ready);
        Ok(Outcome::RolledBack)
    }
}
