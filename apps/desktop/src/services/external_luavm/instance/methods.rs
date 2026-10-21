use super::*;

impl LuaInstance {
    pub(super) fn register_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_method("GetService", |_, this, name: String| {
            this.get_service(name.trim())
        });
        methods.add_method("IsLoaded", |_, this, ()| {

            this.require_service(this.host.target.addresses.data_model, "game", "IsLoaded")?;
            crate::process::read_value::<u8>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::data_model::game_loaded())?,
            )
            .map(|loaded| loaded != 0)
            .map_err(lua_error)

        });
        methods.add_method("GetChildren", |lua, this, ()| {
            instance_table(lua, this.children()?)
        });
        methods.add_method("GetDescendants", |lua, this, ()| {
            instance_table(lua, this.descendants()?)
        });
        methods.add_method("FindFirstChild", |_, this, (name, recursive): (String, Option<bool>)| {
            this.find_child(&name, recursive.unwrap_or(false))
        });
        methods.add_method("WaitForChild", |_, this, (name, timeout): (String, Option<f64>)| {
            this.wait_for_child(name.trim(), timeout)
        });
        methods.add_method("FindFirstChildOfClass", |_, this, name: String| {
            this.find_class(&name, false)
        });
        methods.add_method("FindFirstChildWhichIsA", |_, this, (name, recursive): (String, Option<bool>)| {
            this.find_class(&name, recursive.unwrap_or(false))
        });
        methods.add_method("IsA", |_, this, name: String| {
            Ok(class_is_a(&this.class()?, name.trim()))
        });
        methods.add_method("GetFullName", |_, this, ()| this.full_name());
        methods
            .add_method("IsDescendantOf", |_, this, parent: UserDataRef<LuaInstance>| this.is_descendant_of(&parent));
        methods.add_method("GetPlayers", |lua, this, ()| {
            instance_table(lua, this.get_players()?)
        });
        methods.add_method("GetMouse", |_, this, ()| {

            this.require_class("Player", "GetMouse")?;
            Ok(LuaMouse { host: this.host.clone() })

        });
        methods.add_method("GetExtentsSize", |_, this, ()| model_extents(this));
        methods.add_method(
            "Raycast",
            |_,
             this,
             (origin, direction, params): (
                UserDataRef<LuaVector3>,
                UserDataRef<LuaVector3>,
                Option<UserDataRef<LuaRaycastParams>>,
            )| { raycast_workspace(this, *origin, *direction, params.as_deref()) },
        );
        methods.add_method("GetAttribute", |lua, this, name: String| {
            attribute_to_lua(lua, this.attribute(&name)?)
        });
        methods.add_method("GetAttributes", |lua, this, ()| {

            this.check()?;
            let table = lua.create_table()?;
            for name in this.sdk().attribute_names().map_err(lua_error)? {
                if let Some(value) = this.attribute(&name)? {
                    table.set(name, attribute_to_lua(lua, Some(value))?)?;
                }
            }
            Ok(table)

        });
        methods.add_method("SetAttribute", |_, this, (name, value): (String, Value)| {
            this.set_attribute(&name, value)
        });
        methods.add_method("JSONEncode", |_, this, value: Value| {

            this.require_http_service("JSONEncode")?;
            json_encode(value)

        });
        methods.add_method("JSONDecode", |lua, this, value: LuaString| {

            this.require_http_service("JSONDecode")?;
            json_decode(lua, value)

        });
        methods.add_method("HttpGet", |lua, this, (url, options): (String, Option<Value>)| {

            this.require_service(this.host.target.addresses.data_model, "game", "HttpGet")?;
            let headers = super::http::headers_option(options)?;
            let request = super::http::compat_request(reqwest::Method::GET, &url, &[], None, headers.as_ref())?;
            super::http::response_body(lua, this.host.http_request(request)?)

        });
        methods.add_method("HttpGetAsync", |lua, this, (url, options): (String, Option<Value>)| {

            this.require_service(this.host.target.addresses.data_model, "game", "HttpGetAsync")?;
            let headers = super::http::headers_option(options)?;
            let request = super::http::compat_request(reqwest::Method::GET, &url, &[], None, headers.as_ref())?;
            super::http::response_body(lua, this.host.http_request(request)?)

        });
        methods.add_method(
            "HttpPost",
            |lua,
             this,
             (url, body, content_type, headers): (String, LuaString, Option<String>, Option<mlua::Table>)| {

                this.require_service(this.host.target.addresses.data_model, "game", "HttpPost")?;
                let request = super::http::post_request(&url, &body, content_type.as_deref(), headers.as_ref())?;
                super::http::response_body(lua, this.host.http_request(request)?)

            },
        );
        methods.add_method(
            "HttpPostAsync",
            |lua,
             this,
             (url, body, content_type, headers): (String, LuaString, Option<String>, Option<mlua::Table>)| {

                this.require_service(this.host.target.addresses.data_model, "game", "HttpPostAsync")?;
                let request = super::http::post_request(&url, &body, content_type.as_deref(), headers.as_ref())?;
                super::http::response_body(lua, this.host.http_request(request)?)

            },
        );
        methods.add_method("GetAsync", |lua, this, url: String| {

            this.require_http_service("GetAsync")?;
            let request = super::http::simple_request(reqwest::Method::GET, &url, &[])?;
            super::http::response_body(lua, this.host.http_request(request)?)

        });
        methods.add_method("PostAsync", |lua, this, (url, body): (String, LuaString)| {

            this.require_http_service("PostAsync")?;
            let request = super::http::simple_request(reqwest::Method::POST, &url, body.as_bytes().as_ref())?;
            super::http::response_body(lua, this.host.http_request(request)?)

        });
        methods.add_method("RequestAsync", |lua, this, options: mlua::Table| {

            this.require_http_service("RequestAsync")?;
            let request = super::http::request_from_table(&options)?;
            super::http::response_table(lua, this.host.http_request(request)?)

        });
        methods.add_method("GenerateGUID", |_, this, braces: Option<bool>| {

            this.require_http_service("GenerateGUID")?;
            let value = uuid::Uuid::new_v4().to_string();
            Ok(if braces.unwrap_or(true) {
                format!("{{{value}}}")
            } else {
                value
            })

        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| this.name());
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: UserDataRef<LuaInstance>| {
            Ok(this.address == other.address && this.host.target.generation == other.host.target.generation)
        });

    }
}
