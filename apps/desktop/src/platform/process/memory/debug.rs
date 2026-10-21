use super::TargetProcess;

impl std::fmt::Debug for TargetProcess {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {

        formatter
            .debug_struct("TargetProcess")
            .field("pid", &self.pid)
            .field("module_base", &self.module_base)
            .field("module_size", &self.module_size)
            .field("version", &self.version)
            .field("executable_path", &self.executable_path)
            .finish_non_exhaustive()

    }
}
