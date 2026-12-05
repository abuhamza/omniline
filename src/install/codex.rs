//! Codex CLI's `config.toml`: the MCP server entry and the statusline provider selection.

use super::*;

pub(super) const CODEX_SERVER: &str = "omniline";
pub(crate) fn codex_provider_selection(doc: &DocumentMut) -> Option<&Item> {
    doc.get("tui")?.get("status_line_provider")
}

pub(crate) fn is_omniline_codex_provider(selection: &Item) -> bool {
    selection.get("server").and_then(Item::as_str) == Some(CODEX_SERVER)
        && selection.get("tool").and_then(Item::as_str) == Some(CODEX_STATUSLINE_TOOL)
}

pub(super) fn print_codex_setup<W: Write>(config: &str, stdout: &mut W) {
    let Ok(doc) = config.parse::<DocumentMut>() else {
        return;
    };
    if doc
        .get("mcp_servers")
        .and_then(|servers| servers.get(CODEX_SERVER))
        .and_then(|server| server.get("enabled"))
        .and_then(Item::as_bool)
        == Some(false)
    {
        let _ = writeln!(
            stdout,
            "[codex] Omniline registered. Its MCP server is disabled in Codex settings."
        );
    } else if codex_provider_selection(&doc).is_some_and(is_omniline_codex_provider) {
        let _ = writeln!(
            stdout,
            "[codex] Omniline selected. Restart Codex to load it."
        );
    } else {
        let _ = writeln!(
            stdout,
            "[codex] Omniline registered. To switch, restart Codex and select Omniline in /statusline."
        );
    }
}

pub(super) fn ensure_table_mut<'a>(doc: &'a mut Table, key: &str, implicit: bool) -> &'a mut Table {
    if !doc.contains_key(key) {
        let mut tbl = Table::new();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    } else if let Some(inline) = doc[key].as_inline_table().cloned() {
        let mut tbl = inline.into_table();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    } else if !doc[key].is_table() {
        let mut tbl = Table::new();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    }
    doc[key].as_table_mut().expect("table ensured")
}

pub(super) fn patch_codex_toml(existing: Option<&str>, bin_str: &str) -> Result<String, String> {
    let mut doc: DocumentMut = match existing {
        Some(raw) if !raw.trim().is_empty() => raw
            .parse::<DocumentMut>()
            .map_err(|err| format!("invalid Codex config.toml: {err}"))?,
        _ => DocumentMut::new(),
    };

    let features = ensure_table_mut(doc.as_table_mut(), "features", false);
    features["tui_extensions_statusline"] = value(true);

    let servers = ensure_table_mut(doc.as_table_mut(), "mcp_servers", true);
    let omniline_tbl = ensure_table_mut(servers, CODEX_SERVER, false);
    omniline_tbl["command"] = value(bin_str);
    let mut args = Array::new();
    args.push("mcp");
    args.push("codex");
    omniline_tbl["args"] = Item::Value(TomlValue::Array(args));
    if !omniline_tbl.contains_key("env_vars") {
        omniline_tbl["env_vars"] = value(Array::new());
    }
    if let Some(vars) = omniline_tbl["env_vars"].as_array_mut() {
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "CODEX_HOME",
            "NO_COLOR",
        ] {
            if !vars.iter().any(|entry| entry.as_str() == Some(name)) {
                vars.push(name);
            }
        }
    }

    let enabled = omniline_tbl.get("enabled").and_then(Item::as_bool) != Some(false);
    if enabled && codex_provider_selection(&doc).is_none() {
        let mut provider = toml_edit::InlineTable::new();
        provider.insert("server", TomlValue::from(CODEX_SERVER));
        provider.insert("tool", TomlValue::from(CODEX_STATUSLINE_TOOL));
        if !doc.contains_key("tui") {
            doc["tui"] = Item::Table(Table::new());
        }
        let tui = doc["tui"]
            .as_table_like_mut()
            .ok_or("expected Codex tui settings to be a table")?;
        tui.insert("status_line_provider", value(provider));
    }

    Ok(doc.to_string())
}

pub(super) fn unpatch_codex_toml(existing: &str) -> Result<Option<String>, String> {
    let mut doc = existing
        .parse::<DocumentMut>()
        .map_err(|err| format!("invalid Codex config.toml: {err}"))?;
    let mut changed = false;

    if let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut)
        && servers.remove(CODEX_SERVER).is_some()
    {
        changed = true;
        if servers.is_empty() {
            doc.remove("mcp_servers");
        }
    }
    if codex_provider_selection(&doc).is_some_and(is_omniline_codex_provider)
        && let Some(tui) = doc.get_mut("tui").and_then(Item::as_table_like_mut)
    {
        tui.remove("status_line_provider");
        changed = true;
    }

    if changed {
        Ok(Some(doc.to_string()))
    } else {
        Ok(None)
    }
}
