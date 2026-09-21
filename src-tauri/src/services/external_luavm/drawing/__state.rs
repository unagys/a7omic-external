use super::*;

static __active_drawings: OnceLock<Mutex<Vec<Weak<Mutex<DrawingState>>>>> = OnceLock::new();
static __next_session_key: AtomicU64 = AtomicU64::new(1);
static __next_image_key: AtomicU64 = AtomicU64::new(0xA7_0000_0000);

#[derive(Clone, Debug)]
pub(in crate::services::external_luavm) enum DrawingKind {
    Square {
        size: LuaVector2,
        filled: bool,
        thickness: f32,
        rounding: f32,
    },
    Line {
        from: LuaVector2,
        to: LuaVector2,
        thickness: f32,
    },
    Circle {
        radius: f32,
        sides: u16,
        filled: bool,
        thickness: f32,
    },
    Text {
        text: String,
        outline: bool,
        center: bool,
        font: u8,
        size: f32,
    },
    Triangle {
        points: [LuaVector2; 3],
        filled: bool,
        thickness: f32,
    },
    Quad {
        points: [LuaVector2; 4],
        filled: bool,
        thickness: f32,
    },
    Image {
        size: LuaVector2,
        rounding: f32,
        encoded: Arc<[u8]>,
        image: Option<AvatarImage>,
    },
}

impl DrawingKind {
    pub(super) fn new(value: &str) -> mlua::Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "square" => Ok(Self::Square {
                size: LuaVector2::default(),
                filled: false,
                thickness: 1.0,
                rounding: 0.0,
            }),
            "line" => Ok(Self::Line {
                from: LuaVector2::default(),
                to: LuaVector2::default(),
                thickness: 1.0,
            }),
            "circle" => Ok(Self::Circle {
                radius: 0.0,
                sides: 32,
                filled: false,
                thickness: 1.0,
            }),
            "text" => Ok(Self::Text {
                text: String::new(),
                outline: false,
                center: false,
                font: 0,
                size: 16.0,
            }),
            "triangle" => Ok(Self::Triangle {
                points: [LuaVector2::default(); 3],
                filled: false,
                thickness: 1.0,
            }),
            "quad" => Ok(Self::Quad {
                points: [LuaVector2::default(); 4],
                filled: false,
                thickness: 1.0,
            }),
            "image" => Ok(Self::Image {
                size: LuaVector2 { x: 50.0, y: 50.0 },
                rounding: 0.0,
                encoded: Arc::from([]),
                image: None,
            }),
            _ => Err(lua_error(
                "Drawing.new expects Square, Line, Circle, Text, Triangle, Quad, or Image",
            )),
        }
    }

    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Square { .. } => "Square",
            Self::Line { .. } => "Line",
            Self::Circle { .. } => "Circle",
            Self::Text { .. } => "Text",
            Self::Triangle { .. } => "Triangle",
            Self::Quad { .. } => "Quad",
            Self::Image { .. } => "Image",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_defaults_match_the_public_drawing_contract() {
        let DrawingKind::Image { size, rounding, .. } = DrawingKind::new("Image").unwrap() else {
            panic!("Image did not create an image drawing");
        };

        assert_eq!(size.x, 50.0);
        assert_eq!(size.y, 50.0);
        assert_eq!(rounding, 0.0);
    }
}

#[derive(Clone, Debug)]
pub(in crate::services::external_luavm) struct DrawingObjectState {
    pub(super) id: u64,
    pub(super) kind: DrawingKind,
    pub(super) color: LuaColor3,
    pub(super) transparency: f32,
    pub(super) visible: bool,
    pub(super) position: LuaVector2,
    pub(super) z_index: i32,
}

#[derive(Debug)]
pub(in crate::services::external_luavm) struct DrawingState {
    pub(super) generation: String,
    pub(super) session_id: u64,
    pub(super) next_id: u64,
    pub(super) objects: BTreeMap<u64, DrawingObjectState>,
    pub(super) hotkeys: Vec<(String, bool)>,
}

pub(in crate::services::external_luavm) fn begin_drawing_state(
    generation: String,
) -> Arc<Mutex<DrawingState>> {
    let state = Arc::new(Mutex::new(DrawingState {
        generation,
        session_id: __next_session_key
            .fetch_add(1, AtomicOrdering::Relaxed)
            .max(1),
        next_id: 1,
        objects: BTreeMap::new(),
        hotkeys: Vec::new(),
    }));
    let mut active = __active_drawings
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock();
    active.retain(|state| state.strong_count() > 0);
    active.push(Arc::downgrade(&state));

    state
}

pub(in crate::services::external_luavm) fn active_drawing_states() -> Vec<Arc<Mutex<DrawingState>>>
{
    let mut active = __active_drawings
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock();
    let states = active.iter().filter_map(Weak::upgrade).collect::<Vec<_>>();
    active.retain(|state| state.strong_count() > 0);

    states
}

pub(in crate::services::external_luavm) fn has_drawings(host: &LuaVmHost) -> bool {
    !host.drawings.lock().objects.is_empty()
}

pub(in crate::services::external_luavm) fn set_hotkeys(
    state: &Mutex<DrawingState>,
    hotkeys: Vec<(String, bool)>,
) {
    let previous = std::mem::replace(&mut state.lock().hotkeys, hotkeys);
    drop(previous);
}

pub(in crate::services::external_luavm) fn next_image_key() -> u64 {
    __next_image_key
        .fetch_add(1, AtomicOrdering::Relaxed)
        .max(1)
}
