use super::*;

impl LuaInstance {
    pub(super) fn register_identity<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_meta_field(MetaMethod::Type.name(), "Instance");
        fields.add_field_method_get("Address", |_, this| {

            this.check()?;
            i64::try_from(this.address).map_err(lua_error)

        });
        fields.add_field_method_get("Name", |_, this| this.name());
        fields.add_field_method_set("Name", |_, this, value: String| {
            this.write_string_in_place(this.name_address()?, &value, "Name")
        });
        fields.add_field_method_get("ClassName", |_, this| this.class());
        fields.add_field_method_get("Parent", |_, this| this.parent());
        fields.add_field_method_get("PlaceId", |_, this| {

            this.require_service(this.host.target.addresses.data_model, "game", "PlaceId")?;
            read_u64_field(this, offsets::data_model::place_id())

        });
        fields.add_field_method_get("GameId", |_, this| {

            this.require_service(this.host.target.addresses.data_model, "game", "GameId")?;
            read_u64_field(this, offsets::data_model::game_id())

        });
        fields.add_field_method_get("JobId", |_, this| {

            this.require_service(this.host.target.addresses.data_model, "game", "JobId")?;
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::data_model::job_id())?)
                .map_err(lua_error)

        });
        fields.add_field_method_get("LocalPlayer", |_, this| {

            this.require_service(this.host.target.addresses.players, "Players", "LocalPlayer")?;
            Ok((this.host.target.addresses.local_player != 0)
                .then(|| this.host.instance(this.host.target.addresses.local_player)))

        });
        fields.add_field_method_get("PlayerAdded", |_, this| {

            this.require_service(this.host.target.addresses.players, "Players", "PlayerAdded")?;
            Ok(LuaPlayerSignal { host: this.host.clone(), kind: PlayerSignalKind::Added })

        });
        fields.add_field_method_get("PlayerRemoving", |_, this| {

            this.require_service(this.host.target.addresses.players, "Players", "PlayerRemoving")?;
            Ok(LuaPlayerSignal { host: this.host.clone(), kind: PlayerSignalKind::Removing })

        });
        fields.add_field_method_get("InputBegan", |_, this| {

            this.require_service(this.host.user_input_service()?, "UserInputService", "InputBegan")?;
            Ok(LuaSignal { host: this.host.clone(), kind: SignalKind::Began })

        });
        fields.add_field_method_get("InputEnded", |_, this| {

            this.require_service(this.host.user_input_service()?, "UserInputService", "InputEnded")?;
            Ok(LuaSignal { host: this.host.clone(), kind: SignalKind::Ended })

        });
        fields.add_field_method_get("RenderStepped", |_, this| {

            this.require_named_service("RunService", "RenderStepped")?;
            Ok(LuaFrameSignal {
                host: this.host.clone(),
                kind: FrameSignalKind::RenderStepped,
            })

        });
        fields.add_field_method_get("Heartbeat", |_, this| {

            this.require_named_service("RunService", "Heartbeat")?;
            Ok(LuaFrameSignal { host: this.host.clone(), kind: FrameSignalKind::Heartbeat })

        });
        fields.add_field_method_get("Stepped", |_, this| {

            this.require_named_service("RunService", "Stepped")?;
            Ok(LuaFrameSignal { host: this.host.clone(), kind: FrameSignalKind::Stepped })

        });
        fields.add_field_method_get("CurrentCamera", |_, this| {

            this.require_service(this.host.target.addresses.workspace, "Workspace", "CurrentCamera")?;
            this.read_pointer(offsets::workspace::current_camera())

        });
        fields.add_field_method_get("Character", |_, this| {

            this.require_class("Player", "Character")?;
            this.read_pointer(offsets::player::model_instance())

        });
        fields.add_field_method_get("Team", |_, this| {

            this.require_class("Player", "Team")?;
            this.read_pointer(offsets::player::team())

        });
        fields.add_field_method_get("PrimaryPart", |_, this| {

            this.require_class("Model", "PrimaryPart")?;
            this.sdk()
                .primary_part()
                .map(|part| part.map(|part| this.host.instance(part.address)))
                .map_err(lua_error)

        });
        fields.add_field_method_get("UserId", |_, this| {

            this.require_class("Player", "UserId")?;
            read_u64_field(this, offsets::player::user_id())

        });
        fields.add_field_method_get("DisplayName", |_, this| {

            this.require_class("Player", "DisplayName")?;
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::player::display_name())?)
                .map_err(lua_error)

        });
        fields.add_field_method_set("DisplayName", |_, this, value: String| {

            this.require_class("Player", "DisplayName")?;
            this.write_string_in_place(this.checked_address(offsets::player::display_name())?, &value, "DisplayName")

        });

    }
}
