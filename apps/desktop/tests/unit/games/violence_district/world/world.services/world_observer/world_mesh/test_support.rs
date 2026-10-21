use super::*;

impl Meshes {
    #[cfg(test)]
    pub(in super::super) fn wait_for_meshes(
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
            let remaining = deadline.checked_duration_since(Instant::now()).ok_or_else(|| {
                format!(
                        "world mesh load timed out with {missing} unresolved parts: {:?}",
                        self.failures
                            .iter()
                            .map(|(request, error)| (request.id, error))
                            .collect::<Vec<_>>()
                    )
            })?;
            if let Some(ready) = self.mailbox.result.wait(remaining) {
                self.ready = ready;
            }
            self.refresh(observations)?;

        }

    }
}
