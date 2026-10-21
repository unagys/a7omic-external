use super::*;

struct Fixture {
    lua: Lua,
    lease: UiLease,
    guard: Arc<RunGuard>,
    drawings: Arc<Mutex<DrawingState>>,
}

impl Fixture {
    fn new(source: &str) -> Self {

        let lua = Lua::new();
        let guard = Arc::new(RunGuard::new(Arc::new(AtomicBool::new(false)), None));
        let mut target = super::super::tests::fake_target();
        target.generation = uuid::Uuid::new_v4().to_string();
        let drawings = begin_drawing_state(target.generation.clone());
        let lease = begin_ui(&uuid::Uuid::new_v4().to_string(), "ui fixture", &target, &guard, &drawings);
        install_data_types(&lua, &lua.globals()).unwrap();
        install_ui(&lua, &lua.globals(), &lease.state).unwrap();
        lua.load(source).exec().unwrap();
        let fixture = Self { lua, lease, guard, drawings };
        fixture.frame();
        fixture

    }

    fn frame(&self) {

        let builders = {

            let mut state = self.lease.state.lock();
            state
                .tabs
                .iter_mut()
                .map(|tab| {

                    tab.frame += 1;
                    tab.busy = true;
                    tab.draft.clear();
                    (
                        LuaTab {
                            state: self.lease.state.clone(),
                            name: tab.name.clone(),
                            epoch: tab.epoch,
                            frame: tab.frame,
                        },
                        tab.callback.clone(),
                    )

                })
                .collect::<Vec<_>>()

        };
        for (tab, callback) in builders {

            callback.call::<()>(tab.clone()).unwrap();
            let mut state = self.lease.state.lock();
            if let Some(current) = state.tabs.iter_mut().find(|current| current.epoch == tab.epoch) {

                current.busy = false;
                current.sections = std::mem::take(&mut current.draft);

            }

        }
        publish(&self.lease.state);

    }

    fn dto(&self, id: &str) -> UiWidgetDto {

        self.lease
            .state
            .lock()
            .snapshot()
            .tabs
            .into_iter()
            .flat_map(|tab| tab.sections)
            .flat_map(|section| section.widgets)
            .find(|widget| widget.id == id)
            .unwrap()

    }

    fn value(&self, id: &str) -> JsonValue {

        self.lease.state.lock().widget(id).unwrap().dto.value.clone()

    }

    fn request(&self, action: UiAction) -> ExternalLuaVmUiRequest {

        let state = self.lease.state.lock();
        ExternalLuaVmUiRequest {
            run_id: state.run_id.clone(),
            target_generation: state.generation.clone(),
            action,
        }

    }

    fn change(&self, id: &str, value: JsonValue) {

        let widget = self.dto(id);
        set_external_luavm_ui(self.request(UiAction::Value { id: id.to_string(), scope: widget.scope, value }))
            .unwrap();

    }

    fn apply(&self) {

        for (id, callback, values) in apply_actions(&self.lease.state, false, |_| false).unwrap() {

            callback.call::<()>(callback_values(&self.lua, values).unwrap()).unwrap();
            self.lease.state.lock().widget_mut(&id).unwrap().callback_busy = false;

        }

    }
}

#[test]
fn public_widget_calls_preserve_values_and_callback_arguments() {

    let fixture = Fixture::new(
        r#"
        calls = {}
        UI.AddTab("Tools", function(tab)
            local section = tab:Section("Options", "Left", {"One", "Two"}, 350)
            local enabled = section:Toggle("enabled", "Enabled", true, function(value) calls.enabled = value end)
            local binding = section:Keybind("binding", Enum.KeyCode.F, "hold")
            binding:SetKey(Enum.KeyCode.MouseButton5)
            assert(binding:GetKey() == 6 and binding:GetKeyName() == "x2")
            binding:SetKey(Enum.KeyCode.F)
            binding:AddToHotkey("Tool", "enabled")
            section:SliderInt("count", "Count", 1, 20, 4)
            section:SliderFloat("scale", "Scale", 0, 1, 0.25, "%.2f")
            local choice = section:Combo("choice", "Choice", {"North", "South"}, 0, function(index, text) calls.index = index calls.text = text end)
            section:Button("Apply", 90, 30, function() calls.button = true end)
            section:InputText("name", "Name", "starter", function(value) calls.name = value end)
            section:Text("Details")
            section:Tip("Read these settings")
            section:Spacing()
            section:ColorPicker("color", 0.1, 0.2, 0.3, 0.4, function(color, alpha) calls.red = color.R calls.alpha = alpha end)
            section:ColorPicker2("front", {1, 0, 0, 1}, "back", {0, 0, 1, 0.5}, function(front, a, back, b) calls.front = front.G calls.back = back.R calls.a = a calls.b = b end)
            if not initialized then
                choice:Add("East")
                choice:Remove("North")
                assert(#choice:GetItems() == 2 and choice:GetText() == "South")
                enabled:SetValue(false)
                UI.SetValue("scale", 0.75)
                initialized = true
            end
            assert(enabled.value == false and enabled:GetValue() == false)
            assert(UI.GetValue("scale") == 0.75)
        end)
    "#,
    );
    fixture.apply();
    fixture.frame();
    assert_eq!(fixture.value("enabled"), json!(false));
    assert_eq!(fixture.dto("choice").options, vec!["South", "East"]);
    fixture.change("choice", json!(1));
    fixture.change("color", json!([0.6, 0.4, 0.2, 0.8]));
    fixture.change("front", json!([0.0, 0.75, 0.0, 0.4]));
    fixture.change("back", json!([0.5, 0.0, 1.0, 0.6]));
    fixture.change("name", json!("changed"));
    fixture.change("count", json!(100));
    fixture.apply();
    fixture
        .lua
        .load(
            r#"
        assert(calls.enabled == false)
        assert(calls.index == 1 and calls.text == "East")
        assert(calls.name == "changed")
        assert(math.abs(calls.red - 0.6) < 0.00001 and calls.alpha == 0.8)
        assert(calls.front == 0.75 and calls.back == 0.5 and calls.a == 0.4 and calls.b == 0.6)
        local r, g, b, a = UI.GetValue("color")
        assert(r == 0.6 and g == 0.4 and b == 0.2 and a == 0.8)
        assert(UI.GetValue("count") == 20)
    "#,
        )
        .exec()
        .unwrap();
    let button = fixture.lease.state.lock().snapshot().tabs[0].sections[0]
        .widgets
        .iter()
        .find(|widget| widget.kind == "button")
        .unwrap()
        .clone();
    assert_eq!(button.width, Some(90.0));
    assert_eq!(button.height, Some(30.0));
    set_external_luavm_ui(fixture.request(UiAction::Click { id: button.id, scope: button.scope })).unwrap();
    fixture.apply();
    fixture.lua.load("assert(calls.button == true)").exec().unwrap();

}

#[test]
fn stale_pages_and_recreated_tabs_reject_old_controls() {

    let fixture = Fixture::new(
        r#"
        function menu(tab)
            local section = tab:Section("Pages", "Left", {"First", "Second"})
            if section.page == 0 then section:Toggle("first", "First")
            else section:Toggle("second", "Second") end
            section:Button("Press", function() end)
        end
        UI.AddTab("Tools", menu)
    "#,
    );
    let first = fixture.dto("first");
    let snapshot = fixture.lease.state.lock().snapshot();
    let section = &snapshot.tabs[0].sections[0];
    let old_button = section.widgets.last().unwrap().clone();
    let page_action = UiAction::Page {
        id: section.id.clone(),
        scope: section.scope.clone(),
        value: 1,
    };
    set_external_luavm_ui(fixture.request(page_action.clone())).unwrap();
    fixture.apply();
    assert!(
        set_external_luavm_ui(fixture.request(UiAction::Value {
            id: first.id,
            scope: first.scope,
            value: json!(true)
        }))
        .is_err()
    );
    fixture.frame();
    assert_eq!(fixture.dto("second").value, json!(false));
    assert!(
        set_external_luavm_ui(fixture.request(UiAction::Click {
            id: old_button.id,
            scope: old_button.scope
        }))
        .is_err()
    );
    fixture.lua.load("UI.RemoveTab('Tools'); UI.AddTab('Tools', menu)").exec().unwrap();
    fixture.frame();
    assert!(set_external_luavm_ui(fixture.request(page_action)).is_err());

}

#[test]
fn runs_and_targets_cannot_share_inputs_and_closed_menus_release_hotkeys() {

    let first = Fixture::new(
        "UI.AddTab('Tab', function(t) local s = t:Section('Options', 'Left'); s:Toggle('same', 'Same', true); s:Keybind('key', 70, 'always'):AddToHotkey('Action', 'same') end)",
    );
    let second =
        Fixture::new("UI.AddTab('Tab', function(t) t:Section('Options', 'Left'):Toggle('same', 'Same', true) end)");
    first.change("same", json!(false));
    first.apply();
    assert_eq!(second.value("same"), json!(true));
    let mut request = first.request(UiAction::Value {
        id: "same".to_string(),
        scope: first.dto("same").scope,
        value: json!(true),
    });
    request.target_generation = "another target".to_string();
    assert!(set_external_luavm_ui(request.clone()).is_err());
    let generation = first.lease.state.lock().generation.clone();
    request.target_generation = generation.clone();
    first.guard.cancel.store(true, Ordering::Release);
    assert!(set_external_luavm_ui(request.clone()).is_err());
    let drawings = first.drawings.clone();
    drop(first);
    assert!(set_external_luavm_ui(request).is_err());
    let mut frame = crate::shared::frame::RenderFrame::default();
    drawing::append_external_drawings(&mut frame, &generation, WindowBounds { x: 0, y: 0, width: 1920, height: 1080 });
    assert!(frame.commands.is_empty());
    drop(drawings);

}

#[test]
fn keybind_modes_suppress_focus_return_edges_and_publish_hotkeys() {

    let fixture = Fixture::new(
        r#"
        UI.AddTab("Keys", function(tab)
            local s = tab:Section("Modes", "Left")
            s:Toggle("on", "Enabled", true)
            s:Keybind("toggle", 70, "toggle"):AddToHotkey("Action", "on")
            s:Keybind("hold", 70, "hold")
            s:Keybind("click", 70, "click")
            s:Keybind("always", 0, "always")
        end)
    "#,
    );
    apply_actions(&fixture.lease.state, true, |_| true).unwrap();
    assert_eq!(fixture.value("toggle"), json!(false));
    assert_eq!(fixture.value("click"), json!(false));
    assert_eq!(fixture.value("hold"), json!(true));
    assert_eq!(fixture.value("always"), json!(true));
    apply_actions(&fixture.lease.state, true, |_| false).unwrap();
    apply_actions(&fixture.lease.state, true, |_| true).unwrap();
    assert_eq!(fixture.value("toggle"), json!(true));
    assert_eq!(fixture.value("click"), json!(true));
    apply_actions(&fixture.lease.state, true, |_| true).unwrap();
    assert_eq!(fixture.value("click"), json!(false));
    apply_actions(&fixture.lease.state, false, |_| false).unwrap();
    assert_eq!(fixture.value("hold"), json!(false));
    apply_actions(&fixture.lease.state, true, |_| true).unwrap();
    assert_eq!(fixture.value("toggle"), json!(true));
    assert_eq!(fixture.value("click"), json!(false));
    publish(&fixture.lease.state);
    assert_eq!(
        fixture.lease.state.lock().hotkeys,
        vec![("Action  [f · toggle]".to_string(), true)]
    );
    fixture.lua.load("UI.SetValue('on', false)").exec().unwrap();
    publish(&fixture.lease.state);
    assert!(fixture.lease.state.lock().hotkeys.is_empty());

}

#[test]
fn unchanged_menus_skip_snapshot_work_and_keep_hotkey_updates() {

    let fixture = Fixture::new("");
    let initial = {

        let state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 1);
        state.published.clone().unwrap()

    };
    for _ in 0..32 {
        publish(&fixture.lease.state);
    }
    {

        let state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 1);
        assert_eq!(state.published.as_ref(), Some(&initial));
        assert_eq!(state.revision, initial.revision);

    }

    fixture.lua.load(
        "UI.AddTab('Tools', function(t) local s = t:Section('Options', 'Left'); s:Toggle('enabled', 'Enabled', true); s:Keybind('key', 70, 'always'):AddToHotkey('Action', 'enabled') end)",
    ).exec().unwrap();
    fixture.frame();
    let populated = {

        let mut state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 2);
        assert!(!state.hotkeys.is_empty());
        state.hotkeys.clear();
        state.published.clone().unwrap()

    };
    for _ in 0..32 {
        publish(&fixture.lease.state);
    }
    {

        let state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 2);
        assert_eq!(state.published.as_ref(), Some(&populated));
        assert!(!state.hotkeys.is_empty());

    }

    fixture.lua.load("UI.RemoveTab('Tools')").exec().unwrap();
    publish(&fixture.lease.state);
    {

        let mut state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 3);
        assert!(state.published.as_ref().unwrap().tabs.is_empty());
        assert!(state.hotkeys.is_empty());
        state.closed = true;

    }
    publish(&fixture.lease.state);
    let closed = {

        let state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, 4);
        assert!(state.published.as_ref().unwrap().closed);
        state.published.clone().unwrap()

    };
    publish(&fixture.lease.state);
    let state = fixture.lease.state.lock();
    assert_eq!(state.publish_snapshots, 4);
    assert_eq!(state.published.as_ref(), Some(&closed));
    drop(state);

    for header in 0..4 {

        let count = {

            let mut state = fixture.lease.state.lock();
            let cached = state.published.as_mut().unwrap();
            match header {

                0 => cached.run_id.push_str(" changed"),
                1 => cached.name.push_str(" changed"),
                2 => cached.target_generation.push_str(" changed"),
                3 => cached.revision = cached.revision.wrapping_add(1),
                _ => unreachable!(),

            }
            state.publish_snapshots

        };
        publish(&fixture.lease.state);
        let state = fixture.lease.state.lock();
        assert_eq!(state.publish_snapshots, count + 1);
        assert_eq!(state.published.as_ref(), Some(&state.snapshot()));

    }

}

#[test]
fn borrowed_ui_projection_matches_the_owned_snapshot() {

    let fixture = Fixture::new(
        r#"
        UI.AddTab("Tools", function(tab)
            local section = tab:Section("Options", "Left", {"One", "Two"}, 350)
            section:Toggle("enabled", "Enabled", true)
            section:Tip("template tip")
            section:Text("Note")
            section:SliderFloat("scale", "Scale", 0, 1, 0.25, "%.2f")
            tab:Section("Extra", "Right"):Spacing()
        end)
        UI.AddTab("Other", function(tab) tab:Section("Other", "Left"):Text("Other") end)
    "#,
    );
    let mut state = fixture.lease.state.lock();
    let original = state.snapshot();
    assert!(state.matches_snapshot(&original));

    for field in 0..33 {

        let mut published = original.clone();
        match field {

            0 => published.run_id.push_str(" changed"),
            1 => published.name.push_str(" changed"),
            2 => published.target_generation.push_str(" changed"),
            3 => published.revision = published.revision.wrapping_add(1),
            4 => published.closed = !published.closed,
            5 => published.tabs.clear(),
            6 => published.tabs[0].id.push_str(" changed"),
            7 => published.tabs[0].label.push_str(" changed"),
            8 => published.tabs[0].sections.clear(),
            9 => published.tabs[0].sections[0].id.push_str(" changed"),
            10 => published.tabs[0].sections[0].scope.push_str(" changed"),
            11 => published.tabs[0].sections[0].label.push_str(" changed"),
            12 => published.tabs[0].sections[0].side.push_str(" changed"),
            13 => published.tabs[0].sections[0].pages.push("changed".to_string()),
            14 => published.tabs[0].sections[0].page += 1,
            15 => published.tabs[0].sections[0].max_height = Some(351.0),
            16 => published.tabs[0].sections[0].widgets.clear(),
            17 => published.tabs[0].sections[0].widgets[0].id.push_str(" changed"),
            18 => published.tabs[0].sections[0].widgets[0].scope.push_str(" changed"),
            19 => published.tabs[0].sections[0].widgets[0].kind.push_str(" changed"),
            20 => published.tabs[0].sections[0].widgets[0].label.push_str(" changed"),
            21 => published.tabs[0].sections[0].widgets[0].value = json!(false),
            22 => published.tabs[0].sections[0].widgets[0].minimum = Some(1.0),
            23 => published.tabs[0].sections[0].widgets[0].maximum = Some(1.0),
            24 => published.tabs[0].sections[0].widgets[0].format = Some("changed".to_string()),
            25 => published.tabs[0].sections[0].widgets[0].options.push("changed".to_string()),
            26 => published.tabs[0].sections[0].widgets[0].key = Some(71),
            27 => published.tabs[0].sections[0].widgets[0].mode = Some("changed".to_string()),
            28 => published.tabs[0].sections[0].widgets[0].tip = Some("changed".to_string()),
            29 => published.tabs[0].sections[0].widgets[0].parent_id = Some("changed".to_string()),
            30 => published.tabs[0].sections[0].widgets[0].hotkey_label = Some("changed".to_string()),
            31 => published.tabs[0].sections[0].widgets[0].width = Some(90.0),
            32 => published.tabs[0].sections[0].widgets[0].height = Some(30.0),
            _ => unreachable!(),

        }
        assert_eq!(state.matches_snapshot(&published), published == state.snapshot(), "field {field}");
        assert!(!state.matches_snapshot(&published), "field {field}");

    }

    for level in 0..3 {

        let mut published = original.clone();
        match level {

            0 => published.tabs.swap(0, 1),
            1 => published.tabs[0].sections.swap(0, 1),
            2 => published.tabs[0].sections[0].widgets.swap(0, 1),
            _ => unreachable!(),

        }
        assert!(!state.matches_snapshot(&published), "order {level}");
        assert_eq!(state.matches_snapshot(&published), published == state.snapshot(), "order {level}");

    }

    state.tabs[0].sections[0].page = 99;
    state.tabs[0].busy = true;
    state.tabs[0].draft.clear();
    assert!(state.matches_snapshot(&original));
    assert_eq!(state.snapshot(), original);
    state.tabs[0].busy = false;

    let template = state.tabs[0].sections[0].widgets[0].clone();
    state.tabs[0].sections[0].widgets[0].label = "ignored template label".to_string();
    state.tabs[0].sections[0].widgets[0].value = json!(false);
    state.tabs[0].sections[0].widgets[0].options.push("ignored option".to_string());
    state.widgets.get_mut("enabled").unwrap().dto.scope = "ignored live scope".to_string();
    state.widgets.get_mut("enabled").unwrap().dto.tip = Some("ignored live tip".to_string());
    assert!(state.matches_snapshot(&original));
    assert_eq!(state.snapshot(), original);
    state.tabs[0].sections[0].widgets[0] = template;

    state.widgets.get_mut("enabled").unwrap().dto.id = "live_enabled".to_string();
    let renamed = state.snapshot();
    assert_eq!(renamed.tabs[0].sections[0].widgets[0].id, "live_enabled");
    assert!(state.matches_snapshot(&renamed));
    assert!(!state.matches_snapshot(&original));
    state.widgets.get_mut("enabled").unwrap().dto.id = "enabled".to_string();

    let section = state.tabs[0].sections[0].id.clone();
    state.pages.insert(section.clone(), 999);
    let out_of_range = state.snapshot();
    assert_eq!(out_of_range.tabs[0].sections[0].page, 999);
    assert!(state.matches_snapshot(&out_of_range));
    assert!(!state.matches_snapshot(&original));
    state.pages.remove(&section);

    state.tabs[0].sections[0].widgets[0].scope = "template scope".to_string();
    state.tabs[0].sections[0].widgets[0].tip = Some("template tip".to_string());
    let widget = state.widgets.get_mut("enabled").unwrap();
    widget.dto.scope = "ignored live scope".to_string();
    widget.dto.tip = Some("ignored live tip".to_string());
    widget.dto.value = json!(false);
    let current = state.snapshot();
    assert_eq!(current.tabs[0].sections[0].widgets[0].scope, "template scope");
    assert_eq!(current.tabs[0].sections[0].widgets[0].tip.as_deref(), Some("template tip"));
    assert!(state.matches_snapshot(&current));
    assert!(!state.matches_snapshot(&original));

    state.widgets.remove("enabled");
    let fallback = state.snapshot();
    assert_eq!(fallback.tabs[0].sections[0].widgets[0].value, json!(true));
    assert!(state.matches_snapshot(&fallback));
    assert!(!state.matches_snapshot(&current));

    let section = state.tabs[0].sections[0].id.clone();
    state.pages.insert(section, 1);
    let paged = state.snapshot();
    assert_eq!(paged.tabs[0].sections[0].page, 1);
    assert!(state.matches_snapshot(&paged));
    assert!(!state.matches_snapshot(&fallback));
    state.widgets.get_mut("scale").unwrap().dto.minimum = Some(f64::NAN);
    let non_finite = state.snapshot();
    assert_eq!(state.matches_snapshot(&non_finite), non_finite == state.snapshot());
    assert!(!state.matches_snapshot(&non_finite));

}

#[test]
fn closing_a_lease_publishes_once_and_keeps_the_owned_cache() {

    let fixture = Fixture::new(
        "UI.AddTab('Tools', function(t) t:Section('Options', 'Left'):Toggle('enabled', 'Enabled', true) end)",
    );
    let shared = fixture.lease.state.clone();
    let (previous, count) = {

        let state = shared.lock();
        (state.published.clone().unwrap(), state.publish_snapshots)

    };
    drop(fixture);
    let closed = {

        let state = shared.lock();
        assert!(state.closed);
        assert!(state.published.as_ref().unwrap().closed);
        assert!(state.published.as_ref().unwrap().tabs.is_empty());
        assert_eq!(state.publish_snapshots, count + 1);
        assert_eq!(state.revision, previous.revision.saturating_add(1));
        state.published.clone().unwrap()

    };
    publish(&shared);
    let state = shared.lock();
    assert_eq!(state.publish_snapshots, count + 1);
    assert_eq!(state.published.as_ref(), Some(&closed));

}

#[test]
fn hotkey_labels_keep_the_first_160_unicode_scalars() {

    let fixture = Fixture::new(
        "UI.AddTab('Keys', function(t) local s = t:Section('Options', 'Left'); s:Toggle('enabled', 'Enabled', true); binding = s:Keybind('key', 70, 'always') end)",
    );
    let set_label: mlua::Function =
        fixture.lua.load("return function(label) binding:AddToHotkey(label, 'enabled') end").eval().unwrap();
    assert!(apply_actions(&fixture.lease.state, true, |_| false).unwrap().is_empty());

    for count in [159, 160, 161] {

        let labels = [
            ("ascii", "a".repeat(count)),
            ("multibyte", "\u{4e2d}".repeat(count)),
            ("supplementary", "\u{10400}".repeat(count)),
            ("combining", format!("{}\u{0301}", "a".repeat(count - 1))),
        ];
        for (name, label) in labels {

            assert_eq!(label.chars().count(), count, "{name} {count}");
            set_label.call::<()>(label.as_str()).unwrap();
            publish(&fixture.lease.state);
            let expected = format!("{}  [f · always]", label.chars().take(160).collect::<String>());
            assert_eq!(fixture.lease.state.lock().hotkeys, vec![(expected, true)], "{name} {count}");

        }

    }

}
