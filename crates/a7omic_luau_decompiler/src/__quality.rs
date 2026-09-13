use std::collections::HashSet;

use luau_core::decompiler::semantic_check::Severity;

fn identifier_at(text: &str, offset: usize, identifier: &str) -> bool {

    let end = offset + identifier.len();
    let before = text[..offset].chars().next_back();
    let after = text[end..].chars().next();
    let boundary = |value: Option<char>| {
        value.is_none_or(|character| !(character.is_ascii_alphanumeric() || character == '_'))
    };

    boundary(before) && boundary(after)

}

fn contains_identifier(text: &str, identifier: &str) -> bool {

    text.match_indices(identifier)
        .any(|(offset, _)| identifier_at(text, offset, identifier))

}

fn local_without_value(line: &str) -> Option<&str> {

    let declaration = line.trim().strip_prefix("local ")?.trim();
    if declaration.contains(['=', ',', ' ', '\t'])
        || declaration.is_empty()
        || !declaration
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return None;
    }
    Some(declaration)

}

fn assignment<'a>(line: &'a str, identifier: &str) -> Option<&'a str> {

    let line = line.trim();
    let suffix = line.strip_prefix(identifier)?;
    if !identifier_at(line, 0, identifier) {
        return None;
    }
    suffix.trim_start().strip_prefix('=').map(str::trim_start)

}

fn check_initialization(source: &str) -> Result<(), String> {

    let mut pending = HashSet::new();
    for (index, line) in source.lines().enumerate() {
        if let Some(identifier) = local_without_value(line) {
            pending.insert(identifier.to_string());
            continue;
        }
        let identifiers = pending.iter().cloned().collect::<Vec<_>>();
        for identifier in identifiers {
            let Some(value) = assignment(line, &identifier) else {
                continue;
            };
            if contains_identifier(value, &identifier) {
                return Err(format!(
                    "structured source reads uninitialized local {identifier} on line {}",
                    index + 1
                ));
            }
            pending.remove(&identifier);
        }
    }
    Ok(())

}

/**BEGIN accept */
pub(crate) fn accept(source: &str, proto_count: usize) -> Result<(), String> {

    if source.trim().is_empty() {
        return Err("structured source is empty".to_string());
    }
    let findings = luau_core::decompiler::semantic_check::check(source, Some(proto_count));
    if let Some(finding) = findings
        .into_iter()
        .find(|finding| finding.severity == Severity::Wrong)
    {
        return Err(format!(
            "structured source failed {}: {}",
            finding.check, finding.detail
        ));
    }
    check_initialization(source)?;

    let lua = mlua::Lua::new();
    lua.load(source)
        .into_function()
        .map_err(|error| format!("structured source does not compile: {error}"))?;
    Ok(())

}

/**BEGIN brand */
pub(crate) fn brand(source: &str) -> String {

    let body = source
        .lines()
        .skip_while(|line| {
            line.starts_with("-- PumbaDecompiler") || line.starts_with("-- Luau Decompiler v")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "-- A7OMIC Luau Decompiler\n-- structured source reconstructed from Luau bytecode\n\n{}\n",
        body.trim_start()
    )

}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn rejects_uninitialized_self_update() {

        let source = "local total = 0\nlocal sel0\nsel0 = sel0 + 1\nreturn sel0";
        let error = check_initialization(source).unwrap_err();

        assert!(error.contains("sel0"));

    }

    #[test]
    fn accepts_initialized_update() {

        let source = "local total\ntotal = 0\ntotal = total + 1\nreturn total";

        assert!(check_initialization(source).is_ok());

    }

}
