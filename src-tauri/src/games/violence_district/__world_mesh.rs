use std::collections::{BTreeMap, VecDeque};

use super::*;

const __MAX_RETIRED_MESHES: usize = 128;
const __MAX_RETIRED_BYTES: usize = 64 * 1024 * 1024;

type MeshCache = HashMap<u64, Arc<WorldMeshGeometry>>;

struct Retired {
    meshes: VecDeque<(u64, Arc<WorldMeshGeometry>, usize)>,
    bytes: usize,
    capacity: usize,
    budget: usize,
}

impl Retired {
    fn new(capacity: usize, budget: usize) -> Self {
        Self {
            meshes: VecDeque::new(),
            bytes: 0,
            capacity,
            budget,
        }
    }

    fn update(&mut self, requested: &[Request], ready: &mut MeshCache) {
        // restore this scope before retiring the old one into the same budget.
        self.meshes.retain(|(id, mesh, bytes)| {
            if !wanted(requested, *id) {
                return true;
            }
            ready.insert(*id, Arc::clone(mesh));
            self.bytes -= *bytes;
            false
        });
        ready.retain(|id, mesh| {
            if wanted(requested, *id) {
                return true;
            }
            self.insert(*id, Arc::clone(mesh));
            false
        });
    }

    fn insert(&mut self, id: u64, mesh: Arc<WorldMeshGeometry>) {
        let bytes = mesh_bytes(&mesh);
        if self.capacity == 0 || bytes > self.budget {
            return;
        }
        while self.meshes.len() >= self.capacity || self.bytes > self.budget - bytes {
            let (_, _, expired) = self
                .meshes
                .pop_front()
                .expect("retired mesh budget must match entries");
            self.bytes -= expired;
        }
        self.meshes.push_back((id, mesh, bytes));
        self.bytes += bytes;
    }
}

fn mesh_bytes(mesh: &WorldMeshGeometry) -> usize {
    use std::mem::size_of_val;

    [
        size_of_val(mesh),
        size_of_val(mesh.vertices.as_ref()),
        size_of_val(mesh.triangles.as_ref()),
        size_of_val(mesh.edges.as_ref()),
        size_of_val(mesh.render_vertices.as_ref()),
        size_of_val(mesh.render_indices.as_ref()),
        12 * std::mem::size_of::<usize>(),
    ]
    .into_iter()
    .fold(0, usize::saturating_add)
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Request {
    id: u64,
    anchor: usize,
}

struct Retry {
    at: Instant,
    error: Arc<str>,
}

#[derive(Debug, Default)]
struct Mailbox {
    request: LatestSlot<Option<Vec<Request>>>,
    result: LatestSlot<MeshCache>,
    failures: LatestSlot<Vec<(Request, Arc<str>)>>,
}

pub(super) struct Meshes {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    ready: MeshCache,
    failures: Vec<(Request, Arc<str>)>,
}

impl Meshes {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mut roots = Vec::new();
        Self::spawn_with_loader(move |id, anchor| load_mesh(Some(&process), id, anchor, &mut roots))
    }

    fn spawn_with_loader(
        loader: impl FnMut(u64, usize) -> Result<MeshAsset, String> + Send + 'static,
    ) -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let running = Arc::new(AtomicBool::new(true));
        let worker_mailbox = Arc::clone(&mailbox);
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-meshes".into())
            .spawn(move || run(loader, worker_mailbox, worker_running))
            .map_err(|error| format!("world mesh worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            ready: HashMap::new(),
            failures: Vec::new(),
        })
    }

    pub(super) fn refresh(
        &mut self,
        observations: &mut [WorldEntityObservation],
    ) -> Result<(), String> {
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            return Err("world mesh worker stopped before profile cleanup".into());
        }
        let mut requested = observations
            .iter()
            .flat_map(|entity| {
                entity.geometry.iter().filter_map(move |part| {
                    part.mesh_id.map(|id| Request {
                        id,
                        anchor: entity.address,
                    })
                })
            })
            .collect::<Vec<_>>();
        requested.sort_unstable();
        requested.dedup();
        if requested.len() > __MAX_WORLD_NODES {
            return Err("world mesh request limit exceeded".into());
        }
        if let Some(ready) = self.mailbox.result.take() {
            self.ready = ready;
        }
        if let Some(failures) = self.mailbox.failures.take() {
            self.failures = failures;
        }
        self.ready.retain(|id, _| wanted(&requested, *id));
        self.failures.retain(|(failed, _)| {
            !self.ready.contains_key(&failed.id) && requested.binary_search(failed).is_ok()
        });
        for part in observations
            .iter_mut()
            .flat_map(|entity| &mut entity.geometry)
        {
            if let Some(id) = part.mesh_id {
                part.mesh = self.ready.get(&id).map(Arc::clone);
            }
        }
        self.mailbox.request.publish(Some(requested));
        Ok(())
    }

    pub(super) fn record_issues(&self, observation: &mut WorldObservation) {
        for (request, error, instances) in summarized_failures(&self.failures) {
            let instances = (instances > 1).then(|| format!(" ({instances} instances)"));

            record_issue(
                observation,
                request.anchor,
                "mesh asset",
                format_args!(
                    "{}: {}{}",
                    request.id,
                    failure_summary(&error),
                    instances.as_deref().unwrap_or("")
                ),
            );
        }
    }

    #[cfg(test)]
    pub(super) fn wait_for_meshes(
        &mut self,
        observations: &mut [WorldEntityObservation],
        timeout: Duration,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        self.refresh(observations)?;
        loop {
            let missing = observations
                .iter()
                .flat_map(|entity| &entity.geometry)
                .filter(|part| part.mesh_id.is_some() && part.mesh.is_none())
                .count();
            if missing == 0 {
                return Ok(());
            }
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| {
                    format!("world mesh load timed out with {missing} unresolved parts")
                })?;
            if let Some(ready) = self.mailbox.result.wait(remaining) {
                self.ready = ready;
            }
            self.refresh(observations)?;
        }
    }
}

fn summarized_failures(failures: &[(Request, Arc<str>)]) -> Vec<(Request, Arc<str>, usize)> {
    let mut summary = BTreeMap::<u64, (Request, Arc<str>, usize)>::new();

    for (request, error) in failures {
        summary
            .entry(request.id)
            .and_modify(|(_, _, instances)| *instances += 1)
            .or_insert((*request, Arc::clone(error), 1));
    }
    summary.into_values().collect()
}

fn failure_summary(error: &str) -> &str {
    if error.contains("401 Unauthorized") {
        "asset delivery unauthorized"
    } else if error.contains("local cache unavailable")
        || error.contains("not in a current typed mesh cache")
    {
        "mesh cache unavailable"
    } else {
        error
    }
}

impl Drop for Meshes {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.publish(None);
        // decoding owns its reader until the current asset returns.
        drop(self.thread.take());
    }
}

fn run(
    mut loader: impl FnMut(u64, usize) -> Result<MeshAsset, String>,
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
) {
    let mut ready = MeshCache::new();
    let mut retired = Retired::new(__MAX_RETIRED_MESHES, __MAX_RETIRED_BYTES);
    let mut retry = HashMap::<Request, Retry>::new();
    while running.load(Ordering::Acquire) {
        let Some(mut requested) = mailbox.request.wait_blocking() else {
            break;
        };
        loop {
            if !running.load(Ordering::Acquire) {
                return;
            }
            if let Some(next) = mailbox.request.take() {
                let Some(next) = next else {
                    return;
                };
                requested = next;
            }
            retired.update(&requested, &mut ready);
            retry.retain(|request, _| requested.binary_search(request).is_ok());
            let now = Instant::now();
            let Some(request) = requested.iter().copied().find(|request| {
                !ready.contains_key(&request.id)
                    && retry.get(request).is_none_or(|retry| now >= retry.at)
            }) else {
                publish(&mailbox, &ready, &retry, &requested);
                break;
            };
            let result = loader(request.id, request.anchor).and_then(build_mesh_geometry);
            if !running.load(Ordering::Acquire) {
                return;
            }
            match result {
                Ok(mesh) => {
                    ready.insert(request.id, Arc::new(mesh));
                    retry.retain(|candidate, _| candidate.id != request.id);
                }
                Err(error) => {
                    retry.insert(
                        request,
                        Retry {
                            at: Instant::now() + __MESH_RETRY_DELAY,
                            error: error.into(),
                        },
                    );
                }
            }
            if let Some(next) = mailbox.request.take() {
                let Some(next) = next else {
                    return;
                };
                requested = next;
            }
            retired.update(&requested, &mut ready);
            retry.retain(|request, _| requested.binary_search(request).is_ok());
            publish(&mailbox, &ready, &retry, &requested);
        }
    }
}

fn publish(
    mailbox: &Mailbox,
    ready: &MeshCache,
    retry: &HashMap<Request, Retry>,
    requested: &[Request],
) {
    let failures = requested
        .iter()
        .filter_map(|request| {
            let failure = retry.get(request)?;
            (!ready.contains_key(&request.id)).then(|| (*request, Arc::clone(&failure.error)))
        })
        .take(__MAX_WORLD_ISSUES)
        .collect();
    mailbox.failures.publish(failures);
    mailbox.result.publish(ready.clone());
}

fn wanted(requested: &[Request], id: u64) -> bool {
    requested
        .binary_search_by_key(&id, |request| request.id)
        .is_ok()
}

#[cfg(test)]
#[path = "__world_mesh_tests.rs"]
mod tests;
