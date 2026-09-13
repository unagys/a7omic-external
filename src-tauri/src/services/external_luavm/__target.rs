use super::*;

#[derive(Clone)]
pub(crate) struct ExternalLuaVmTarget {
    pub(super) process: Arc<dyn LuaVmProcess>,
    pub(super) input: Option<Arc<Mutex<WindowsInput>>>,
    pub(super) app: Option<AppHandle>,
    pub(super) addresses: ResolvedAddresses,
    pub(super) generation: String,
}

impl ExternalLuaVmTarget {
    pub(crate) fn live(
        process: TargetProcess,
        addresses: ResolvedAddresses,
        auth: AuthControl,
        auth_service: AuthService,
        state: SharedState,
        app: AppHandle,
        generation: String,
    ) -> Self {
        let input = Arc::new(Mutex::new(WindowsInput::with_auth(auth_service)));
        let reader = LiveLuaVmProcess {
            process,
            auth,
            state,
            generation: generation.clone(),
        };

        Self {
            process: Arc::new(reader),
            input: Some(input),
            app: Some(app),
            addresses,
            generation,
        }
    }

    pub(super) fn require_current(&self) -> Result<(), String> {
        self.process.require_current()
    }

    pub(crate) fn scripts(&self) -> Result<LuauScriptScanDto, String> {
        let deadline = Instant::now() + __script_scan_timeout;
        self.require_current()?;
        let scan = luau_decompiler::scan_scripts(
            self.process.as_ref(),
            self.addresses.data_model,
            || {
                if Instant::now() >= deadline {
                    return Err("external LuaVM script scan timed out".to_string());
                }
                self.require_current()
            },
        )?;

        Ok(scan.dto())
    }

    pub(crate) fn bytecode(
        &self,
        script_address: &str,
    ) -> Result<ExternalLuaVmBytecodeDto, String> {
        self.require_current()?;
        let address = luau_decompiler::parse_address(script_address)?;
        let (script, bytecode) = self.read_script(address)?;
        self.require_current()?;
        let hash = luau_decompiler::fnv1a64_decimal(&bytecode.bytes);

        Ok(ExternalLuaVmBytecodeDto {
            script: script.dto(),
            encoding: "base64",
            bytecode: base64::engine::general_purpose::STANDARD.encode(&bytecode.bytes),
            bytecode_bytes: bytecode.bytes.len(),
            compressed_bytes: bytecode.compressed_bytes,
            hash,
        })
    }

    pub(crate) fn hash(&self, script_address: &str) -> Result<ExternalLuaVmHashDto, String> {
        self.require_current()?;
        let address = luau_decompiler::parse_address(script_address)?;
        let (script, bytecode) = self.read_script(address)?;
        self.require_current()?;

        Ok(ExternalLuaVmHashDto {
            script: script.dto(),
            bytecode_bytes: bytecode.bytes.len(),
            hash: luau_decompiler::fnv1a64_decimal(&bytecode.bytes),
        })
    }

    pub(crate) fn decompile(
        &self,
        script_address: &str,
    ) -> Result<ExternalLuaVmDecompileDto, String> {
        self.require_current()?;
        let address = luau_decompiler::parse_address(script_address)?;
        let (script, bytecode) = self.read_script(address)?;
        let bytecode_bytes = bytecode.bytes.len();
        let hash = luau_decompiler::fnv1a64_decimal(&bytecode.bytes);
        let source = luau_decompiler::decompile(bytecode.bytes, __decompile_timeout)?;
        self.require_current()?;

        Ok(ExternalLuaVmDecompileDto {
            script: script.dto(),
            source_bytes: source.len(),
            source,
            bytecode_bytes,
            hash,
            decompiler: a7omic_luau_decompiler::ATTRIBUTION,
        })
    }

    fn read_script(&self, address: usize) -> Result<(LuauScript, LuauBytecode), String> {
        let script = luau_decompiler::require_script(
            self.process.as_ref(),
            self.addresses.data_model,
            address,
        )?;
        let bytecode = luau_decompiler::read_script_bytecode(self.process.as_ref(), &script)?;

        Ok((script, bytecode))
    }
}

pub(super) trait LuaVmProcess: ProcessIo {
    fn require_current(&self) -> Result<(), String>;
    fn module_base(&self) -> usize;
    fn module_size(&self) -> usize;
    fn client_bounds(&self) -> Option<WindowBounds>;
    fn client_size(&self) -> Option<(u32, u32)> {
        self.client_bounds()
            .map(|bounds| (bounds.width, bounds.height))
    }
    fn foreground(&self) -> bool;
    fn target_hwnd(&self) -> usize;
    fn cursor_position(&self) -> Option<Vec2>;
    fn client_version(&self) -> &str;
    fn executable_sha256(&self) -> &str;
    fn device_id(&self) -> Option<String>;
    fn check_private_data(
        &self,
        address: usize,
        count: usize,
        writable: bool,
    ) -> Result<(), String>;
    fn write_private_data(&self, address: usize, bytes: &[u8]) -> Result<(), String>;
    fn write_fastflag(&self, offset: usize, bytes: &[u8; 4]) -> Result<(), String>;
    fn can_write(&self) -> bool;
}

struct LiveLuaVmProcess {
    process: TargetProcess,
    auth: AuthControl,
    state: SharedState,
    generation: String,
}

impl LiveLuaVmProcess {
    fn require_target_current(&self) -> Result<(), String> {
        if self
            .state
            .read(|state| state.target_generation.as_deref() != Some(self.generation.as_str()))
        {
            return Err("external LuaVM target changed; submit a new run".to_string());
        }
        if !self.process.is_alive() {
            return Err("external LuaVM target identity is no longer current".to_string());
        }

        Ok(())
    }
}

impl ProcessIo for LiveLuaVmProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        self.process.read_bytes(address, buffer)
    }
}

impl LuaVmProcess for LiveLuaVmProcess {
    fn require_current(&self) -> Result<(), String> {
        self.auth.require_active()?;
        self.require_target_current()
    }

    fn module_base(&self) -> usize {
        self.process.module_base
    }

    fn module_size(&self) -> usize {
        self.process.module_size
    }

    fn client_bounds(&self) -> Option<WindowBounds> {
        self.process.client_bounds()
    }

    fn client_size(&self) -> Option<(u32, u32)> {
        self.process.client_size()
    }

    fn foreground(&self) -> bool {
        self.process.should_show_overlay()
    }

    fn target_hwnd(&self) -> usize {
        self.process.hwnd.0 as usize
    }

    fn cursor_position(&self) -> Option<Vec2> {
        crate::platform::platform_input::cursor_position(self.process.hwnd)
    }

    fn client_version(&self) -> &str {
        &self.process.version
    }

    fn executable_sha256(&self) -> &str {
        self.process.identity_sha256()
    }

    fn device_id(&self) -> Option<String> {
        self.auth.snapshot().device_id
    }

    fn check_private_data(
        &self,
        address: usize,
        count: usize,
        writable: bool,
    ) -> Result<(), String> {
        self.process.check_private_data(address, count, writable)
    }

    fn write_private_data(&self, address: usize, bytes: &[u8]) -> Result<(), String> {
        self.require_current()?;
        self.process
            .write_private_data(address, bytes, || self.require_target_current())
    }

    fn write_fastflag(&self, offset: usize, bytes: &[u8; 4]) -> Result<(), String> {
        self.require_current()?;
        self.auth.require_active()?;
        if self.process.version != offsets::fastflags::__client_version {
            return Err(format!(
                "FastFlag offsets target {}, attached target is {}",
                offsets::fastflags::__client_version,
                self.process.version
            ));
        }
        if offset.saturating_add(bytes.len()) > self.process.module_size {
            return Err("FastFlag offset exceeds the target module".to_string());
        }
        let address = self
            .process
            .module_base
            .checked_add(offset)
            .ok_or_else(|| "FastFlag address overflow".to_string())?;
        self.process
            .write_bytes(address, bytes)
            .map_err(|error| format!("FastFlag write failed: {error}"))?;
        self.require_current()
    }

    fn can_write(&self) -> bool {
        self.process.can_write()
    }
}

pub(super) struct RunGuard {
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) deadline: Option<Instant>,
    pub(super) host_calls: AtomicU32,
    pub(super) slice_started: Mutex<Instant>,
    forced_yield: AtomicBool,
    continuous_vm_slices: AtomicU32,
}

impl RunGuard {
    pub(super) fn new(cancel: Arc<AtomicBool>, deadline: Option<Instant>) -> Self {
        Self {
            cancel,
            deadline,
            host_calls: AtomicU32::new(0),
            slice_started: Mutex::new(Instant::now()),
            forced_yield: AtomicBool::new(false),
            continuous_vm_slices: AtomicU32::new(0),
        }
    }

    pub(super) fn check(&self) -> mlua::Result<()> {
        if self.cancel.load(Ordering::Acquire) {
            return Err(LuaError::RuntimeError(__cancelled.to_string()));
        }
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Err(LuaError::RuntimeError(__timed_out.to_string()));
        }

        Ok(())
    }

    pub(super) fn host_call(&self) -> mlua::Result<()> {
        self.check()?;
        if self.host_calls.fetch_add(1, Ordering::Relaxed) >= __host_call_limit {
            return Err(LuaError::RuntimeError(
                "external LuaVM host-call limit exceeded".to_string(),
            ));
        }

        Ok(())
    }

    pub(super) fn remaining(&self) -> mlua::Result<Option<Duration>> {
        self.check()?;
        Ok(self
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now())))
    }

    pub(super) fn bound(&self, limit: Duration) -> mlua::Result<Duration> {
        Ok(self
            .remaining()?
            .map_or(limit, |remaining| remaining.min(limit)))
    }

    pub(super) fn start_slice(&self) {
        self.host_calls.store(0, Ordering::Release);
        self.forced_yield.store(false, Ordering::Release);
        *self.slice_started.lock() = Instant::now();
    }

    pub(super) fn slice_due(&self) -> mlua::Result<bool> {
        self.check()?;
        Ok(self.slice_started.lock().elapsed()
            >= crate::runtime::display_frame_interval().min(__vm_slice_limit))
    }

    pub(super) fn mark_forced_yield(&self) {
        self.forced_yield.store(true, Ordering::Release);
    }

    pub(super) fn finish_slice(&self) -> mlua::Result<bool> {
        let forced = self.forced_yield.swap(false, Ordering::AcqRel);
        if forced {
            let slices = self
                .continuous_vm_slices
                .fetch_add(1, Ordering::AcqRel)
                .saturating_add(1);
            if slices >= __continuous_vm_slice_limit {
                return Err(lua_error(format!(
                    "external LuaVM stopped sustained CPU use after {__continuous_vm_slice_limit} continuous VM slices"
                )));
            }
        } else {
            self.continuous_vm_slices.store(0, Ordering::Release);
        }

        Ok(forced)
    }
}

#[derive(Clone)]
pub(super) struct LuaVmHost {
    pub(super) target: ExternalLuaVmTarget,
    pub(super) guard: Arc<RunGuard>,
    pub(super) workspace_write: bool,
    pub(super) workspace_delete: bool,
    pub(super) unsafe_mode: bool,
    pub(super) workspace_root: Arc<PathBuf>,
    pub(super) input_enabled: Arc<AtomicBool>,
    pub(super) input_signals: Arc<Mutex<InputSignals>>,
    pub(super) drawings: Arc<Mutex<DrawingState>>,
    pub(super) scheduler: Arc<Mutex<SchedulerState>>,
    pub(super) frame_signals: Arc<Mutex<FrameSignals>>,
    pub(super) player_signals: Arc<Mutex<PlayerSignals>>,
    pub(super) ui: Arc<Mutex<UiState>>,
}

impl LuaVmHost {
    pub(super) fn check(&self) -> mlua::Result<()> {
        self.guard.host_call()?;
        self.target.require_current().map_err(lua_error)
    }

    pub(super) fn require_unsafe(&self, capability: &str) -> mlua::Result<()> {
        self.check()?;
        if !self.unsafe_mode {
            return Err(lua_error(format!(
                "{capability} requires unsafe LuaVM mode for this run"
            )));
        }

        Ok(())
    }

    pub(super) fn require_workspace_write(&self) -> mlua::Result<()> {
        self.check()?;
        if !self.workspace_write {
            return Err(lua_error(
                "workspace writes require Workspace write for this run",
            ));
        }

        Ok(())
    }

    pub(super) fn require_workspace_delete(&self) -> mlua::Result<()> {
        self.check()?;
        if !self.workspace_write || !self.workspace_delete {
            return Err(lua_error(
                "workspace deletes require both Workspace write and Workspace delete for this run",
            ));
        }

        Ok(())
    }

    pub(super) fn instance(&self, address: usize) -> LuaInstance {
        LuaInstance {
            host: self.clone(),
            address,
        }
    }

    pub(super) fn input(&self) -> mlua::Result<&Mutex<WindowsInput>> {
        self.target
            .input
            .as_deref()
            .ok_or_else(|| lua_error("external LuaVM input is unavailable"))
    }

    pub(super) fn target_hwnd(&self) -> mlua::Result<usize> {
        self.check()?;
        let target = self.target.process.target_hwnd();
        if target == 0 {
            return Err(lua_error("Roblox input target is unavailable"));
        }

        Ok(target)
    }

    pub(super) fn release_input(&self) -> Result<(), String> {
        let Some(input) = self.target.input.as_deref() else {
            return Ok(());
        };
        input.lock().quiesce_owned()
    }

    pub(super) fn scripts(&self) -> mlua::Result<Vec<LuaInstance>> {
        self.check()?;
        let scan = luau_decompiler::scan_scripts(
            self.target.process.as_ref(),
            self.target.addresses.data_model,
            || {
                self.guard.check().map_err(|error| error.to_string())?;
                self.target.require_current()
            },
        )
        .map_err(lua_error)?;

        Ok(scan
            .scripts
            .into_iter()
            .map(|script| self.instance(script.address))
            .collect())
    }

    pub(super) fn bytecode(&self, address: usize) -> mlua::Result<LuauBytecode> {
        self.check()?;
        let script = luau_decompiler::require_script(
            self.target.process.as_ref(),
            self.target.addresses.data_model,
            address,
        )
        .map_err(lua_error)?;
        let bytecode = luau_decompiler::read_script_bytecode(self.target.process.as_ref(), &script)
            .map_err(lua_error)?;
        self.guard.check()?;
        self.target.require_current().map_err(lua_error)?;

        Ok(bytecode)
    }

    pub(super) fn decompile(&self, address: usize) -> mlua::Result<String> {
        let bytecode = self.bytecode(address)?;
        let source =
            luau_decompiler::decompile(bytecode.bytes, self.guard.bound(__decompile_timeout)?)
                .map_err(lua_error)?;
        self.guard.check()?;
        self.target.require_current().map_err(lua_error)?;

        Ok(source)
    }

    pub(super) fn world_to_screen(&self, position: LuaVector3) -> mlua::Result<(LuaVector2, bool)> {
        self.check()?;
        if self.target.addresses.render_engine == 0 {
            return Err(lua_error("Roblox render engine is unavailable"));
        }
        let bounds = self
            .target
            .process
            .client_bounds()
            .ok_or_else(|| lua_error("Roblox viewport is unavailable"))?;
        let matrix: Mat4 = crate::process::read_value(
            self.target.process.as_ref(),
            self.target
                .addresses
                .render_engine
                .checked_add(offsets::visual_engine::__view_matrix)
                .ok_or_else(|| lua_error("external address overflow"))?,
        )
        .map_err(lua_error)?;
        let projected = world_to_screen(
            Vec3 {
                x: position.x,
                y: position.y,
                z: position.z,
            },
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        );
        let Some(projected) = projected else {
            return Ok((LuaVector2::default(), false));
        };
        let visible = projected.x >= 0.0
            && projected.y >= 0.0
            && projected.x <= bounds.width as f32
            && projected.y <= bounds.height as f32;

        Ok((
            LuaVector2 {
                x: projected.x,
                y: projected.y,
            },
            visible,
        ))
    }

    pub(super) fn ping_ms(&self) -> mlua::Result<f32> {
        self.check()?;
        let item = self.target.addresses.ping_item;
        if item == 0 {
            return Err(lua_error("Roblox ping is unavailable"));
        }
        let address = item
            .checked_add(offsets::stats_item::__value)
            .ok_or_else(|| lua_error("Roblox ping address overflow"))?;
        let process = self.target.process.as_ref();
        let value = crate::process::read_value::<f64>(process, address)
            .ok()
            .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
            .map(|value| value as f32)
            .or_else(|| {
                crate::process::read_value::<u64>(process, address)
                    .ok()
                    .filter(|value| (1..=100_000).contains(value))
                    .map(|value| value as f32)
            })
            .or_else(|| {
                crate::process::read_value::<f32>(process, address)
                    .ok()
                    .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
            })
            .ok_or_else(|| lua_error("Roblox ping value is unavailable"))?;
        let ping_ms = if value < 1.0 { value * 1_000.0 } else { value };
        if !ping_ms.is_finite() || ping_ms > 2_000.0 {
            return Err(lua_error("Roblox ping value is invalid"));
        }

        Ok(ping_ms)
    }
}
