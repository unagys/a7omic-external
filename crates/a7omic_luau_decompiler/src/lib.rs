#![allow(non_upper_case_globals)]

mod __bytecode;
mod __emit;
mod __opcode;
mod __quality;

pub const ATTRIBUTION: &str = "A7OMIC Luau Decompiler";

/**BEGIN decompile */
pub fn decompile(bytecode: &[u8]) -> Result<String, String> {

    let chunk = __bytecode::parse(bytecode)?;
    let map = __opcode::detect(&chunk)?;
    let options = luau_lifter::DecompileOptions {
        control_flow_policy: luau_lifter::ControlFlowOutputPolicy::StrictNoSyntheticControl,
        ..Default::default()
    };
    let structured = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        luau_lifter::try_decompile_bytecode_with_options(
            bytecode,
            map.decode_key(),
            None,
            options,
        )
    }))
    .map_err(|_| "primary structured decompiler panicked".to_string())
    .and_then(|result| result);
    if let Ok(source) = structured
        && __quality::accept(&source, chunk.protos.len()).is_ok()
    {
        return Ok(__quality::brand(&source));
    }

    let secondary = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        luau_core::decompile(bytecode).map_err(|error| error.to_string())
    }))
    .map_err(|_| "secondary structured decompiler panicked".to_string())
    .and_then(|result| result);
    match secondary {
        Ok(source) if __quality::accept(&source, chunk.protos.len()).is_ok() => {
            Ok(__quality::brand(&source))
        }
        Ok(_) | Err(_) => __emit::emit(&chunk, map),
    }

}

#[cfg(test)]
mod tests {

    use super::*;

    fn evaluate(source: &str) -> i64 {

        mlua::Lua::new()
            .load(source)
            .eval()
            .unwrap_or_else(|error| panic!("evaluate Luau source: {error}\n{source}"))

    }

    fn round_trip(source: &str, optimization: u8) -> String {

        let bytecode = mlua::chunk::Compiler::new()
            .set_optimization_level(optimization)
            .set_debug_level(2)
            .compile(source)
            .expect("compile Luau fixture");
        let decompiled = decompile(&bytecode).expect("decompile Luau fixture");

        assert_eq!(evaluate(&decompiled), evaluate(source), "{decompiled}");
        decompiled

    }

    #[test]
    fn rejects_truncated_bytecode() {
        let error = decompile(&[9, 3, 1]).unwrap_err();
        assert!(
            error.contains("truncated") || error.contains("string"),
            "{error}"
        );
    }

    #[test]
    fn emits_structured_readable_source() {

        let source = r#"
            local object = { value = 3 }
            function object:add(value)
                self.value += value
                return self.value
            end
            return object:add(4)
        "#;
        let decompiled = round_trip(source, 2);

        assert!(decompiled.contains("function"), "{decompiled}");
        assert!(decompiled.contains("return"), "{decompiled}");
        assert!(!decompiled.contains("__pc"), "{decompiled}");
        assert!(!decompiled.contains("__r["), "{decompiled}");
        assert!(decompiled.starts_with("-- A7OMIC Luau Decompiler"));
        assert!(!decompiled.contains("PumbaDecompiler"));

    }

    #[test]
    fn recovers_structured_loop_source() {

        let source = r#"
            local total = 0
            for i = 1, 5 do
                if i % 2 == 0 then
                    total += i * 3
                else
                    total += i
                end
            end
            return total
        "#;
        let decompiled = round_trip(source, 0);

        assert!(decompiled.contains("for i = 1, 5 do"), "{decompiled}");
        assert!(!decompiled.contains("__pc"), "{decompiled}");
        assert!(!decompiled.contains("__r["), "{decompiled}");

    }

    #[test]
    fn structured_output_preserves_closures_tables_and_varargs() {

        let source = r#"
            local object = { value = 3 }
            function object:add(...)
                for _, value in ipairs({ ... }) do
                    self.value += value
                end
                return self.value
            end
            return object:add(2, 4, 7)
        "#;

        for optimization in [0, 1, 2] {
            let decompiled = round_trip(source, optimization);
            assert!(!decompiled.contains("__pc"), "{decompiled}");
            assert!(!decompiled.contains("__r["), "{decompiled}");
        }

    }

    #[test]
    fn structured_output_preserves_complex_programs() {

        let fixtures = [
            r#"
                local sum = 0
                for i = 1, 8 do
                    if i % 2 == 0 then
                        if i > 4 then
                            for _, value in ipairs({2, 3}) do
                                sum += value * i
                            end
                        else
                            sum += i
                        end
                    else
                        sum -= 1
                    end
                end
                return sum
            "#,
            r#"
                local function counter(start)
                    return function(step)
                        start += step
                        return start
                    end
                end
                local next = counter(4)
                return next(2) * 100 + next(3)
            "#,
            r#"
                local value = 1
                while value < 8 do
                    value *= 2
                end
                repeat
                    value -= 1
                until value <= 5
                return value
            "#,
            r#"
                local object = { value = 3 }
                function object:add(...)
                    for _, value in ipairs({...}) do
                        self.value += value
                    end
                    return self.value
                end
                return object:add(2, 4, 7)
            "#,
            r#"
                local values = {1, 2, 3}
                local value = (not false and #values) or 9
                return -value + 20
            "#,
            r#"
                local function fibonacci(value)
                    if value < 2 then
                        return value
                    end
                    return fibonacci(value - 1) + fibonacci(value - 2)
                end
                return fibonacci(7)
            "#,
            r#"
                local total = 0
                for index = 1, 10 do
                    if index == 8 then
                        break
                    end
                    if index % 3 == 0 then
                        continue
                    end
                    total += index
                end
                return total
            "#,
            r#"
                local function pair(value)
                    return value, value * 2
                end
                local first, second = pair(6)
                return first + second
            "#,
            r#"
                local total = 5
                local function update(delta)
                    total += delta
                    return total
                end
                return update(2) * 10 + update(-1)
            "#,
            r#"
                local values = {}
                for index = 1, 4 do
                    values["key" .. index] = index * 2
                end
                return values.key1 + values.key2 + values.key3 + values.key4
            "#,
        ];

        for source in fixtures {
            for optimization in [0, 1, 2] {
                let decompiled = round_trip(source, optimization);
                assert!(!decompiled.contains("__pc"), "{decompiled}");
                assert!(!decompiled.contains("__r["), "{decompiled}");
            }
        }

    }
}
