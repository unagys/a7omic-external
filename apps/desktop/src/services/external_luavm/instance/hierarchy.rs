use super::*;

impl LuaInstance {
    pub(super) fn parent(&self) -> mlua::Result<Option<Self>> {

        self.check()?;
        self.sdk()
            .parent()
            .map(|parent| parent.map(|parent| self.host.instance(parent.address)))
            .map_err(lua_error)

    }

    pub(super) fn children(&self) -> mlua::Result<Vec<Self>> {

        self.check()?;
        self.sdk()
            .children()
            .map(|children| {
                children
                    .into_iter()
                    .map(|child| self.host.instance(child.address))
                    .collect()
            })
            .map_err(lua_error)

    }

    fn visit_descendants(&self, mut visit: impl FnMut(Self) -> mlua::Result<bool>) -> mlua::Result<()> {

        self.check()?;
        let mut queue = VecDeque::from([(self.address, 0_u16)]);
        let mut seen = HashSet::from([self.address]);
        let mut visited = 0_usize;
        while let Some((address, depth)) = queue.pop_front() {

            self.host.guard.check()?;
            if address != self.address {

                let stop = visit(self.host.instance(address))?;
                visited += 1;
                if stop || visited >= __descendant_limit {
                    break;
                }

            }
            if seen.len() > __descendant_limit || depth >= __descendant_depth {
                continue;
            }
            let instance = Instance::new(self.host.target.process.as_ref(), address);
            for child in instance.children().map_err(lua_error)? {

                // the admission count includes the root.
                if seen.len() > __descendant_limit {
                    break;
                }
                if seen.insert(child.address) {
                    queue.push_back((child.address, depth + 1));
                }

            }

        }

        Ok(())

    }

    pub(super) fn descendants(&self) -> mlua::Result<Vec<Self>> {

        let mut descendants = Vec::new();
        self.visit_descendants(|child| {

            descendants.push(child);
            Ok(false)

        })?;

        Ok(descendants)

    }

    fn find_descendant(&self, mut matches: impl FnMut(&Self) -> mlua::Result<bool>) -> mlua::Result<Option<Self>> {

        let mut found = None;
        self.visit_descendants(|child| {

            if !matches(&child)? {
                return Ok(false);
            }
            found = Some(child);

            Ok(true)

        })?;

        Ok(found)

    }

    pub(super) fn find_child(&self, name: &str, recursive: bool) -> mlua::Result<Option<Self>> {

        if recursive {
            return self.find_descendant(|child| Ok(child.name()? == name));
        }
        self.check()?;
        self.sdk()
            .find_child(name)
            .map(|child| child.map(|child| self.host.instance(child.address)))
            .map_err(lua_error)

    }

    pub(super) fn find_class(&self, class: &str, recursive: bool) -> mlua::Result<Option<Self>> {

        if recursive {
            return self.find_descendant(|child| Ok(class_is_a(&child.class()?, class)));
        }
        for child in self.children()? {
            if class_is_a(&child.class()?, class) {
                return Ok(Some(child));
            }
        }

        Ok(None)

    }

    pub(super) fn wait_for_child(&self, name: &str, timeout: Option<f64>) -> mlua::Result<Option<Self>> {

        let timeout = match timeout {

            Some(seconds) if seconds.is_finite() && seconds >= 0.0 => {
                Some(Duration::from_secs_f64(seconds))
            }
            Some(_) => {
                return Err(lua_error("WaitForChild timeout must be a finite non-negative number"));
            }
            None => None,

        };
        let started = Instant::now();
        loop {

            if let Some(child) = self.find_child(name, false)? {
                return Ok(Some(child));
            }
            let wait = match timeout {

                Some(timeout) => {

                    let remaining = timeout.saturating_sub(started.elapsed());
                    if remaining.is_zero() {
                        return Ok(None);
                    }
                    remaining

                }
                None => crate::runtime::display_frame_interval(),

            };
            let wait = self.host.guard.remaining()?.map_or(wait, |remaining| wait.min(remaining));
            thread::sleep(crate::runtime::display_frame_interval().min(wait));

        }

    }

    pub(super) fn full_name(&self) -> mlua::Result<String> {

        self.check()?;
        let mut address = self.address;
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        for _ in 0..=__descendant_depth {

            self.host.guard.check()?;
            if address == 0 || !seen.insert(address) {
                break;
            }
            let instance = Instance::new(self.host.target.process.as_ref(), address);
            let name = instance.name().map_err(lua_error)?;
            if !name.is_empty() {
                names.push(name);
            }
            let Some(parent) = instance.parent().map_err(lua_error)? else {
                break;
            };
            address = parent.address;

        }
        names.reverse();

        Ok(names.join("."))

    }

    pub(super) fn is_descendant_of(&self, parent: &Self) -> mlua::Result<bool> {

        self.check()?;
        if self.host.target.generation != parent.host.target.generation {
            return Ok(false);
        }
        let mut current = self.parent()?;
        let mut seen = HashSet::new();
        for _ in 0..=__descendant_depth {

            self.host.guard.check()?;
            let Some(instance) = current else {
                return Ok(false);
            };
            if instance.address == parent.address {
                return Ok(true);
            }
            if !seen.insert(instance.address) {
                return Ok(false);
            }
            current = instance.parent()?;

        }

        Ok(false)

    }

    pub(super) fn get_service(&self, name: &str) -> mlua::Result<Option<Self>> {

        self.check()?;
        if self.address != self.host.target.addresses.data_model {
            return Err(lua_error("GetService is only available on game"));
        }
        let known = match name {

            "Workspace" => self.host.target.addresses.workspace,
            "Players" => self.host.target.addresses.players,
            "UserInputService" => self.host.user_input_service()?,
            _ => 0,

        };
        if known != 0 {
            return Ok(Some(self.host.instance(known)));
        }
        for child in self.children()? {
            if child.name()? == name || child.class()? == name {
                return Ok(Some(child));
            }
        }

        Ok(None)

    }

    pub(super) fn get_players(&self) -> mlua::Result<Vec<Self>> {

        if self.address != self.host.target.addresses.players && self.class()? != "Players" {
            return Err(lua_error("GetPlayers is only available on Players"));
        }
        self.children()

    }
}
