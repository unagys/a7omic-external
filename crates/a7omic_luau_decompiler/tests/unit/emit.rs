use super::emit;
use crate::__bytecode::parse;
use crate::__opcode::{Opcode, detect};

#[test]
fn namecall_preserves_an_overlapping_receiver() {

    let fixture = "local object = { value = 17 }; function object:fetch() return self.value end; local function get() return object end; return get():fetch()";
    let bytes = mlua::chunk::Compiler::new().set_optimization_level(0).compile(fixture).unwrap();
    let chunk = parse(&bytes).unwrap();
    let map = detect(&chunk).unwrap();
    let mut overlap = false;
    for proto in &chunk.protos {

        let mut pc = 0;
        while pc < proto.code.len() {

            let word = proto.code[pc];
            let opcode = map.decode(word as u8).unwrap();
            overlap |= opcode == Opcode::NameCall && ((word >> 8) & 255) == ((word >> 16) & 255);
            pc += opcode.length();

        }

    }
    assert!(overlap, "Fixture must exercise the receiver register overwrite");
    let source = emit(&chunk, map).unwrap();
    assert_eq!(mlua::Lua::new().load(&source).eval::<i64>().unwrap(), 17);

}

#[test]
fn captured_generation_scope_preserves_context_and_cancellation() {

    let hex = include_str!("../fixtures/attr_generation.hex").trim();
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(bytes.len(), 2_025);
    let chunk = parse(&bytes).unwrap();
    let source = emit(&chunk, detect(&chunk).unwrap()).unwrap();
    let lua = mlua::Lua::new();
    let export = lua.load(&source).eval::<mlua::Table>().unwrap();
    lua.globals().set("generation", export).unwrap();

    let passed = lua
        .load(
            r#"
        local scope = generation.scope("ShowRoomNPC")
        assert(scope == generation.scope("ShowRoomNPC"))
        local target = { Parent = {}, attributes = {} }
        function target:GetAttribute(key) return self.attributes[key] end
        function target:SetAttribute(key, value) self.attributes[key] = value end

        local first = scope.begin(target, { sword = "Prince Blade", scale = 1 })
        assert(first == 1 and scope.isCurrent(target, first))
        assert(scope.begin(target, { scale = 1, sword = "Prince Blade" }) == nil)
        local second = scope.begin(target, { sword = "Base Sword", scale = 1 })
        assert(second == 2 and not scope.isCurrent(target, first))
        assert(scope.isCurrent(target, second))
        local other = generation.scope("Swords")
        assert(other.begin(target, "Prince Blade") == 1)
        assert(scope.isCurrent(target, second))

        scope.cancel(target)
        assert(scope.get(target) == 3 and not scope.isCurrent(target, second))
        assert(target.attributes._generationCtx_ShowRoomNPC == "")
        local forced = scope.beginForced(target, "same")
        assert(forced == 4)
        assert(scope.beginForced(target, "same") == 5)
        target.Parent = nil
        assert(not scope.isCurrent(target, 5))
        return true
    "#,
        )
        .eval::<bool>()
        .unwrap();
    assert!(passed);

}

#[test]
fn generalized_iteration_preserves_tables_metamethods_and_function_triplets() {

    let fixtures = [
        "local total = 0; for k, v, extra in { [1] = 3, [3] = 5, key = 7 } do assert(extra == nil); total += v end; return total",
        "local t = setmetatable({3,5}, {__iter = function(self) return ipairs(self) end}); local n = 0; for k, v in t do n += k*v end; return n",
        "local t = setmetatable({}, {__call = function(self, state, index) local k = (index or 0)+1; if k <= 3 then return k, k*2 end end}); local n = 0; for k, v in t do n += v end; return n",
        "local n = 0; for k, v in ipairs({3,5}) do n += k*v end; return n",
        "local n = 0; for k, v in pairs({a=3,b=5}) do n += v end; return n",
    ];
    for fixture in fixtures {

        let bytes = mlua::chunk::Compiler::new().set_optimization_level(0).compile(fixture).unwrap();
        let chunk = parse(&bytes).unwrap();
        let source = emit(&chunk, detect(&chunk).unwrap()).unwrap();
        let lua = mlua::Lua::new();
        assert_eq!(lua.load(&source).eval::<i64>().unwrap(), lua.load(fixture).eval::<i64>().unwrap());

    }

}
