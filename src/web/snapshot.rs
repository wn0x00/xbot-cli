//! Bounded views of a captured page. Scope, paging and styles never renumber refs.
use crate::runtime::{BackendError, Res};
use serde_json::json;
use serde_json::Value;

pub(crate) fn valid_frame(value: &str) -> bool {
    value
        .strip_prefix('f')
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

pub(crate) fn valid_ref(value: &str) -> bool {
    let Some((frame, digits)) = value.split_once('e') else {
        return false;
    };
    (frame.is_empty() || valid_frame(frame))
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
}

fn find_ref<'a>(node: &'a Value, reference: &str) -> Option<&'a Value> {
    if node["ref"] == reference {
        return Some(node);
    }
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|child| find_ref(child, reference))
}

fn find_document<'a>(node: &'a Value, name: &Value) -> Option<&'a Value> {
    if node["role"] == "document" && &node["name"] == name {
        return Some(node);
    }
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|child| find_document(child, name))
}

fn selected_tree<'a>(snapshot: &'a Value, display: &Value) -> Option<&'a Value> {
    if let Some(reference) = display["root"].as_str() {
        return find_ref(&snapshot["tree"], reference);
    }
    if let Some(prefix) = display["frame"].as_str() {
        let frame = snapshot["frames"]
            .as_array()?
            .iter()
            .find(|f| f["prefix"] == prefix)?;
        return find_document(&snapshot["tree"], &frame["tree"]["name"])
            .or_else(|| frame.get("tree"));
    }
    snapshot.get("tree")
}

pub(crate) fn frame_in_scope(snapshot: &Value, display: &Value, frame: &Value) -> bool {
    selected_tree(snapshot, display).is_some_and(|tree| {
        frame["owner_ref"]
            .as_str()
            .is_some_and(|reference| find_ref(tree, reference).is_some())
    })
}

pub(crate) fn validate_selection(snapshot: &Value, display: &Value) -> Res<()> {
    let hint = "先运行 web snapshot 查看当前框架目录和真实 ref；展开不会自动重采集或改选其他元素";
    if let Some(prefix) = display["frame"].as_str() {
        let frame = snapshot["frames"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["prefix"] == prefix)
            .ok_or_else(|| {
                BackendError::new(
                    "WEB_FRAME_NOT_FOUND",
                    format!("当前快照没有 iframe {prefix}"),
                )
                .with_hint(hint)
            })?;
        if let Some(reference) = display["root"].as_str() {
            if find_ref(&frame["tree"], reference).is_none() {
                return Err(BackendError::new(
                    "WEB_REF_NOT_FOUND",
                    "--root 不属于所选 iframe 文档",
                )
                .with_hint(hint));
            }
        }
    }
    if let Some(reference) = display["root"].as_str() {
        if find_ref(&snapshot["tree"], reference).is_none() {
            return Err(BackendError::new(
                "WEB_REF_NOT_FOUND",
                format!("当前快照没有元素 {reference}"),
            )
            .with_hint(hint));
        }
        if display["view"] == "raw" {
            return Err(BackendError::new(
                "BAD_INPUT",
                "raw 原始文本不支持 --root；请选择 acctree、tree、compact、table 或 jsonl",
            ));
        }
    }
    Ok(())
}

fn clip(value: &str, limit: usize) -> String {
    let mut size = 0;
    for (index, ch) in value.char_indices() {
        size += match ch {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            ch if ch < '\u{20}' => 6,
            _ => 1,
        };
        if size > limit {
            return format!("{}…[截断]", &value[..index]);
        }
    }
    value.to_owned()
}

fn clipped_value(value: &Value, changed: &mut bool) -> Value {
    match value {
        Value::String(text) if text.chars().count() > 240 => {
            *changed = true;
            json!(clip(text, 240))
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), clipped_value(value, changed)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|value| clipped_value(value, changed))
                .collect(),
        ),
        _ => value.clone(),
    }
}

fn descendant_count(node: &Value) -> usize {
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|child| 1 + descendant_count(child))
        .sum()
}

fn filtered(node: &Value, role: Option<&str>, filter: &str) -> Option<Value> {
    let children: Vec<_> = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|child| filtered(child, role, filter))
        .collect();
    let matches = role.is_none_or(|role| node["role"] == role)
        && format!(
            "{} {} {} {}",
            node["ref"].as_str().unwrap_or(""),
            node["role"].as_str().unwrap_or(""),
            node["name"].as_str().unwrap_or(""),
            node["tag"].as_str().unwrap_or("")
        )
        .to_lowercase()
        .contains(filter);
    if !matches && children.is_empty() {
        return None;
    }
    let mut result = node.clone();
    result["children"] = json!(children);
    if !matches {
        result["filter_context"] = json!(true);
    }
    Some(result)
}

fn prepare_tree(
    node: &Value,
    frames: &[Value],
    full: bool,
    searching: bool,
    depth: usize,
) -> Value {
    let mut result = node.clone();
    let mut truncated = false;
    if !full {
        result["name"] = clipped_value(&node["name"], &mut truncated);
        result["props"] = clipped_value(&node["props"], &mut truncated);
        result["shadow_hosts"] = clipped_value(&node["shadow_hosts"], &mut truncated);
    }
    if truncated {
        if !result["states"].is_object() {
            result["states"] = json!({});
        }
        result["states"]["text_truncated"] = json!(true);
    }
    let mut children = Vec::new();
    let collapse = !full && !searching && depth >= 6 && node["ref"].is_string();
    for child in node["children"].as_array().into_iter().flatten() {
        let frame = frames
            .iter()
            .find(|frame| child["role"] == "document" && child["name"] == frame["tree"]["name"]);
        if let Some(frame) = frame.filter(|_| !full && !searching) {
            if !result["states"].is_object() {
                result["states"] = json!({});
            }
            result["states"]["frame"] = frame["prefix"].clone();
            result["states"]["collapsed"] = json!(true);
        } else if !collapse {
            children.push(prepare_tree(child, frames, full, searching, depth + 1));
        }
    }
    if collapse && descendant_count(node) > 0 {
        if !result["states"].is_object() {
            result["states"] = json!({});
        }
        result["states"]["collapsed_children"] = json!(descendant_count(node));
    }
    result["children"] = json!(children);
    result
}

fn node_records(
    node: &Value,
    parent: Option<&str>,
    parent_node: Option<usize>,
    depth: usize,
    show_tag: bool,
    out: &mut Vec<Value>,
) {
    let index = out.len();
    let mut row = json!({"type":"node","node":index,"parent_node":parent_node,"depth":depth,
        "ref":node["ref"],"parent":parent,"role":node["role"],"name":node["name"]});
    if show_tag {
        if let Some(tag) = node.get("tag").filter(|tag| tag.is_string()) {
            row["tag"] = tag.clone();
        }
    }
    for key in [
        "states",
        "props",
        "level",
        "cursor",
        "shadow_hosts",
        "shadow_modes",
        "xpath_unavailable",
        "filter_context",
    ] {
        if let Some(value) = node.get(key).filter(|value| !value.is_null()) {
            row[key] = value.clone();
        }
    }
    out.push(row);
    let parent = node["ref"].as_str().or(parent);
    for child in node["children"].as_array().into_iter().flatten() {
        node_records(child, parent, Some(index), depth + 1, show_tag, out);
    }
}

fn details(node: &Value) -> String {
    let mut label = String::new();
    for key in ["states", "props"] {
        for (key, value) in node[key].as_object().into_iter().flatten() {
            attribute(&mut label, key, value, true);
        }
    }
    if let Some(level) = node["level"].as_u64().filter(|level| *level > 0) {
        attribute(&mut label, "level", &json!(level), true);
    }
    if node["cursor"] == "pointer" {
        label.push_str(" cursor=pointer");
    }
    if let Some(hosts) = node["shadow_hosts"]
        .as_array()
        .filter(|hosts| !hosts.is_empty())
    {
        label.push_str(&format!(" shadow_hosts={}", quoted(&json!(hosts))));
        if let Some(modes) = node["shadow_modes"].as_array() {
            label.push_str(&format!(" shadow_modes={}", quoted(&json!(modes))));
        }
    }
    if node["filter_context"] == true {
        label.push_str(" [context]");
    }
    if node["xpath_unavailable"] == "closed-shadow-root"
        || node["shadow_modes"]
            .as_array()
            .is_some_and(|modes| modes.iter().any(|mode| mode == "closed"))
    {
        label.push_str(" [不支持：影刀无法使用 closed 内元素，无法生成 XPath]");
    }
    label.trim_start().to_owned()
}

fn frame_records(snapshot: &Value, selected: Option<&Value>, display: &Value) -> Vec<Value> {
    if display["full"] == true || display["filter"].is_string() || display["role"].is_string() {
        return vec![];
    }
    snapshot["frames"].as_array().into_iter().flatten().filter(|frame| {
        selected.is_none_or(|root| frame["owner_ref"].as_str().is_some_and(|reference| find_ref(root, reference).is_some()))
    }).map(|frame| {
        let owner = frame["owner_ref"].as_str().and_then(|reference| find_ref(&snapshot["tree"], reference));
        let parent = snapshot["frames"].as_array().into_iter().flatten().find(|parent| parent["frame_id"] == frame["parent_id"]);
        json!({"type":"frame","frame":frame["prefix"],"parent":parent.map(|parent| &parent["prefix"]),
            "owner_ref":frame["owner_ref"],"name":clip(owner.and_then(|owner| owner["name"].as_str()).unwrap_or(""),160),
            "url":clip(frame["url"].as_str().unwrap_or(""),240),"collapsed":true})
    }).collect()
}

/// All text styles share scope, omission markers and a character budget. JSON
/// envelopes retain the original capture; jsonl is a separate presentation.
pub fn render(snapshot: &Value, display: &Value) -> Option<String> {
    let view = display["view"].as_str().unwrap_or("acctree");
    let jsonl = view == "jsonl";
    let show_tag = display["show_tag"] != false;
    let full = display["full"] == true;
    let max_chars = display["max_chars"]
        .as_u64()
        .map(|n| n as usize)
        .or((!full).then_some(10_000));
    let selected = selected_tree(snapshot, display).filter(|tree| tree.is_object());
    let filter = display["filter"].as_str().unwrap_or("").to_lowercase();
    let searching = display["role"].is_string() || !filter.is_empty();
    let empty = vec![];
    let frames = snapshot["frames"].as_array().unwrap_or(&empty);
    let tree = selected
        .and_then(|tree| filtered(tree, display["role"].as_str(), &filter))
        .map(|tree| prepare_tree(&tree, frames, full, searching, 0));
    let mut records = Vec::new();
    if let Some(tree) = &tree {
        node_records(tree, None, None, 0, show_tag, &mut records);
    }
    let directory = frame_records(snapshot, selected, display);
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let meta = json!({"type":"snapshot","snapshot_id":snapshot["snapshot_id"],"cached":snapshot["snapshot_cached"] == true,
        "title":clip(snapshot["title"].as_str().unwrap_or(""),160),"url":clip(snapshot["url"].as_str().unwrap_or(""),240),
        "frame":display["frame"],"root":display["root"],"view":view,"show_tag":show_tag,"full":full,
        "browser":snapshot["browser_context"]["browser_id"],"tab_id":snapshot["browser_context"]["tab_id"],
        "kind":snapshot["acc_tree_meta"]["kind"],"diff_index":snapshot["acc_tree_meta"]["diff_index"],
        "snapshot_file":snapshot["snapshot_file"].as_str().map(|path|clip(path,160))});
    if jsonl {
        lines.push(meta.to_string());
        rows.extend(directory.iter().map(Value::to_string));
        rows.extend(records.iter().map(Value::to_string));
    } else {
        lines.push("页面快照".into());
        if snapshot["acc_tree_meta"]["kind"] == "diff" {
            lines.push(format!(
                "快照: 增量 #{}",
                snapshot["acc_tree_meta"]["diff_index"]
            ));
        }
        if let Some(id) = snapshot["snapshot_id"].as_str() {
            lines.push(format!(
                "快照: {id}{}",
                if snapshot["snapshot_cached"] == true {
                    "（复用）"
                } else {
                    ""
                }
            ));
        }
        if let Some(url) = snapshot["url"].as_str() {
            lines.push(format!("URL: {}", quoted(&json!(clip(url, 240)))));
        }
        if let Some(tab) = snapshot["browser_context"]["tab_id"].as_i64() {
            lines.push(format!("标签页: {tab}"));
        }
        if let Some(browser) = snapshot["browser_context"]["product_name"].as_str() {
            lines.push(format!("浏览器: {}", quoted(&json!(clip(browser, 160)))));
        }
        if let Some(frame) = display["frame"].as_str() {
            lines.push(format!("范围: frame {frame}"));
        }
        if let Some(root) = display["root"].as_str() {
            lines.push(format!("范围: root {root}"));
        }
        if searching {
            lines.push("筛选树（[context] 为保留层级的祖先；搜索所选范围内的完整树）".into());
        }
        if view == "table" {
            lines.push(
                if show_tag {
                    "ref  parent  role  tag  name  state"
                } else {
                    "ref  parent  role  name  state"
                }
                .into(),
            );
            rows.extend(directory.iter().map(|frame| {
                format!(
                    "{}\t{}\tiframe\t{}{}\towner={} url={} [未展开]",
                    frame["frame"].as_str().unwrap_or("?"),
                    frame["parent"].as_str().unwrap_or("top"),
                    if show_tag { "-\t" } else { "" },
                    quoted(&frame["name"]),
                    frame["owner_ref"].as_str().unwrap_or("?"),
                    quoted(&frame["url"])
                )
            }));
            rows.extend(records.iter().map(|row| {
                format!(
                    "{}\t{}\t{}\t{}{}\t{}",
                    row["ref"].as_str().unwrap_or("-"),
                    row["parent"].as_str().unwrap_or("-"),
                    row["role"].as_str().unwrap_or("generic"),
                    if show_tag {
                        format!("{}\t", row["tag"].as_str().unwrap_or("-"))
                    } else {
                        String::new()
                    },
                    quoted(&row["name"]),
                    details(row)
                )
            }));
        } else if view == "raw" || tree.is_none() && selected.is_none() {
            let raw = display["frame"]
                .as_str()
                .and_then(|prefix| frames.iter().find(|frame| frame["prefix"] == prefix))
                .and_then(|frame| frame["snapshot"].as_str())
                .or_else(|| crate::web::snapshot_text(snapshot))
                .unwrap_or("");
            rows.extend(raw.lines().map(str::to_owned));
        } else if let Some(tree) = &tree {
            if view == "acctree" {
                lines.push("### AccTree".into());
            }
            rows.extend(
                render_tree(&json!({"tree":tree}), display)
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned),
            );
        }
        let directory_lines = directory
            .iter()
            .filter(|_| view != "table")
            .map(|frame| {
                format!(
                    "frame {} parent={} owner={} {} url={} [未展开]",
                    frame["frame"].as_str().unwrap_or("?"),
                    frame["parent"].as_str().unwrap_or("top"),
                    frame["owner_ref"].as_str().unwrap_or("?"),
                    quoted(&frame["name"]),
                    quoted(&frame["url"])
                )
            })
            .collect::<Vec<_>>();
        rows.splice(0..0, directory_lines);
    }
    if jsonl && tree.is_none() && selected.is_none() {
        rows.extend(
            crate::web::snapshot_text(snapshot)
                .unwrap_or("")
                .lines()
                .map(|text| json!({"type":"raw","text":text}).to_string()),
        );
    }
    let total = rows.len();
    let offset = display["offset"].as_u64().unwrap_or(0) as usize;
    let limit = display["limit"].as_u64().map_or(usize::MAX, |n| n as usize);
    let mut count = 0;
    let mut used = lines
        .iter()
        .map(|line| line.chars().count() + 1)
        .sum::<usize>();
    for row in rows.iter().skip(offset).take(limit) {
        let size = row.chars().count() + 1;
        if max_chars.is_some_and(|budget| used.saturating_add(size).saturating_add(700) > budget) {
            break;
        }
        used += size;
        lines.push(row.clone());
        count += 1;
    }
    let mut notices: Vec<String> = Vec::new();
    for key in [
        "frame_warnings",
        "session_warning",
        "snapshot_cache_warning",
    ] {
        if let Some(warnings) = snapshot[key].as_array() {
            notices.extend(
                warnings
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|warning| clip(warning, 160)),
            );
        } else if let Some(warning) = snapshot[key].as_str() {
            notices.push(clip(warning, 160));
        }
    }
    let footer = |count: usize| {
        let mut lines = Vec::new();
        let partial = offset > 0 || offset.saturating_add(count) < total;
        let next = (offset.saturating_add(count) < total).then_some(offset.saturating_add(count));
        let summary = json!({"type":"summary","total_rows":total,"offset":offset,"shown":count,"partial":partial,
        "next_offset":next,"snapshot_id":snapshot["snapshot_id"],"max_chars":max_chars,"overview":!full,
        "warning_count":notices.len(),"warnings":notices.iter().take(1).collect::<Vec<_>>(),
        "hint":"--frame fN / --root ref 展开；--snapshot ID --offset N 续读；超长行增大 --max-chars 或 --full"});
        if jsonl {
            lines.push(summary.to_string());
        } else {
            if partial {
                lines.push(format!(
                    "部分显示: 第 {}-{} 行，共 {total} 行；next_offset={}",
                    if count > 0 { offset + 1 } else { 0 },
                    offset + count,
                    next.map_or_else(|| "无".into(), |next| next.to_string())
                ));
            }
            if !full {
                lines.push("概览：iframe 与深层区域按需展开；长文本已标记截断。--frame fN / --root ref 展开，--full 完整显示。".into());
            }
            if let Some(next) = next {
                lines.push(format!("续读同一快照：保留范围和样式，追加 --snapshot {} --offset {next}；若无进展，增大 --max-chars 或使用 --full",snapshot["snapshot_id"].as_str().unwrap_or("<编号>")));
            }
            if let Some(warning) = notices.first() {
                lines.push(format!(
                    "警告（共 {} 条；完整详情见 --json）: {}",
                    notices.len(),
                    quoted(&json!(warning))
                ));
            }
            if let Some(path) = snapshot["snapshot_file"].as_str() {
                lines.push(format!("快照已保存: {}", quoted(&json!(clip(path, 160)))));
            }
        }
        lines
    };
    loop {
        let tail = footer(count);
        let size = lines
            .iter()
            .chain(&tail)
            .map(|line| line.chars().count() + 1)
            .sum::<usize>();
        if max_chars.is_none_or(|budget| size <= budget) {
            lines.extend(tail);
            break;
        }
        if count > 0 {
            lines.pop();
            count -= 1;
        } else {
            // Tiny budgets retain the version/scope and warnings rather than
            // overflowing on optional page titles, URLs or browser headings.
            lines = if jsonl {
                vec![json!({"type":"snapshot","snapshot_id":snapshot["snapshot_id"],
                "cached":snapshot["snapshot_cached"] == true,"frame":display["frame"],"root":display["root"],
                "view":view,"show_tag":show_tag,"full":full,"metadata_omitted":true}).to_string()]
            } else {
                vec![format!(
                    "页面快照 {}（标题/URL 等头信息已省略）",
                    snapshot["snapshot_id"].as_str().unwrap_or("")
                )]
            };
            lines.extend(tail);
            break;
        }
    }
    Some(lines.join("\n"))
}

fn quoted(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn attribute(label: &mut String, key: &str, value: &Value, compact: bool) {
    if compact {
        if value == true {
            label.push_str(&format!(" {key}"));
        } else {
            label.push_str(&format!(" {key}={}", quoted(value)));
        }
    } else {
        label.push_str(&format!(" [{key}={}]", quoted(value)));
    }
}

fn render_tree(snapshot: &Value, display: &Value) -> Option<String> {
    if display["view"] == "raw" || !snapshot["tree"].is_object() {
        return None;
    }
    fn lines(
        node: &Value,
        prefix: &str,
        branch: &str,
        continuation: &str,
        view: &str,
        show_tag: bool,
        out: &mut Vec<String>,
    ) {
        let compact = view == "compact";
        let acctree = view == "acctree";
        let mut label = node["role"].as_str().unwrap_or("generic").to_owned();
        if let Some(tag) = node["tag"].as_str().filter(|_| show_tag) {
            label.push_str(&format!(" <{tag}>"));
        }
        if compact {
            if let Some(id) = node["ref"].as_str() {
                label = format!("{id} {label}");
            }
        }
        if node["name"].as_str().is_some_and(|s| !s.is_empty()) {
            label.push_str(&format!(" {}", quoted(&node["name"])));
        }
        if !compact {
            if let Some(id) = node["ref"].as_str() {
                label.push_str(&format!(" [ref={id}]"));
            }
        }
        if let Some(states) = node["states"].as_object() {
            for (key, value) in states {
                if acctree && value == true {
                    label.push_str(&format!(" [{key}]"));
                } else {
                    attribute(&mut label, key, value, compact);
                }
            }
        }
        if let Some(level) = node["level"].as_u64().filter(|v| *v != 0) {
            attribute(&mut label, "level", &Value::from(level), compact);
        }
        if node["cursor"] == "pointer" {
            if compact {
                label.push_str(" cursor=pointer");
            } else {
                label.push_str(" [cursor=pointer]");
            }
        }
        if let Some(hosts) = node["shadow_hosts"].as_array().filter(|h| !h.is_empty()) {
            let modes = node["shadow_modes"].as_array();
            let closed = node["xpath_unavailable"] == "closed-shadow-root"
                || modes.is_some_and(|m| m.iter().any(|v| v == "closed"));
            let mode = if closed {
                "closed"
            } else if modes.is_some_and(|m| m.len() == hosts.len() && m.iter().all(|v| v == "open"))
            {
                "open"
            } else {
                "unknown"
            };
            let shadow = format!(
                "shadow-root={mode} hosts={}",
                quoted(&Value::Array(hosts.clone()))
            );
            label.push_str(&if compact {
                format!(" {shadow}")
            } else {
                format!(" [{shadow}]")
            });
            if closed {
                label.push_str(" [不支持：影刀无法使用 closed 内元素，无法生成 XPath]");
            }
        }
        if node["filter_context"] == true {
            label.push_str(" [context]");
        }
        if compact {
            for (key, value) in node["props"].as_object().into_iter().flatten() {
                attribute(&mut label, key, value, true);
            }
        }
        let children = node["children"].as_array();
        let props = node["props"].as_object();
        if acctree
            && (children.is_some_and(|children| !children.is_empty())
                || props.is_some_and(|props| !props.is_empty()))
        {
            label.push(':');
        }
        out.push(format!("{prefix}{branch}{label}"));
        let prefix = format!("{prefix}{continuation}");
        let count = children.map_or(0, Vec::len) + props.map_or(0, |p| p.len());
        let mut index = 0;
        for (key, value) in props.into_iter().flatten().filter(|_| !compact) {
            index += 1;
            out.push(format!(
                "{prefix}{} /{key}: {}",
                if acctree {
                    "-"
                } else if index == count {
                    "└─"
                } else {
                    "├─"
                },
                quoted(value)
            ));
        }
        for child in children.into_iter().flatten() {
            index += 1;
            let last = index == count;
            lines(
                child,
                &prefix,
                if compact {
                    ""
                } else if acctree {
                    "- "
                } else if last {
                    "└─ "
                } else {
                    "├─ "
                },
                if compact || acctree {
                    "  "
                } else if last {
                    "   "
                } else {
                    "│  "
                },
                view,
                show_tag,
                out,
            );
        }
    }
    let mut output = Vec::new();
    {
        let view = display["view"].as_str().unwrap_or("acctree");
        lines(
            &snapshot["tree"],
            "",
            if view == "acctree" { "- " } else { "" },
            if view == "tree" { "" } else { "  " },
            view,
            display["show_tag"] != false,
            &mut output,
        );
    }
    Some(output.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn framed_snapshot() -> Value {
        let nested = json!({"role":"document","name":"f2 /same","children":[
            {"role":"button","ref":"f2e1","name":"Nested target"}]});
        let first = json!({"role":"document","name":"f1 /same","children":[
            {"role":"table","ref":"f1e1","name":"Orders","children":[
                {"role":"row","ref":"f1e2","name":"A001 待审核"}]},
            {"role":"iframe","ref":"f1e3","name":"Detail","children":[nested.clone()]}]});
        let other = json!({"role":"document","name":"f3 /same","children":[
            {"role":"button","ref":"f3e1","name":"Other frame target"}]});
        json!({"snapshot_id":"web-test","document_id":"doc-top","title":"业务系统","url":"https://example.test/",
            "tree":{"role":"fragment","children":[
                {"role":"heading","ref":"e1","name":"Main page"},
                {"role":"iframe","ref":"e2","name":"Orders frame","children":[first.clone()]},
                {"role":"iframe","ref":"e3","name":"Other frame","children":[other.clone()]}]},
            "frames":[
                {"prefix":"f1","frame_id":"id-1","parent_id":"top","owner_ref":"e2","url":"/same","tree":first},
                {"prefix":"f3","frame_id":"id-3","parent_id":"top","owner_ref":"e3","url":"/same","tree":other},
                {"prefix":"f2","frame_id":"id-2","parent_id":"id-1","owner_ref":"f1e3","url":"/same","tree":nested}]})
    }

    #[test]
    fn overview_lists_frames_before_body_without_expanding_their_documents() {
        let data = framed_snapshot();
        let text = render(&data, &json!({})).unwrap();
        assert!(text.contains("frame f1 parent=top owner=e2"));
        assert!(text.contains("frame f2 parent=f1 owner=f1e3"));
        assert!(text.find("frame f1").unwrap() < text.find("- fragment:").unwrap());
        assert!(text.contains("- fragment:\n  - heading \"Main page\" [ref=e1]"));
        assert!(!text.contains("A001 待审核"));
        assert!(!text.contains("Nested target"));
        let full = render(&data, &json!({"full":true})).unwrap();
        assert!(full.contains("- button \"Nested target\" [ref=f2e1]"));
        assert!(full.contains("A001 待审核"));
        assert!(!full.contains("[未展开]"));
    }

    #[test]
    fn frame_and_root_scope_preserve_exact_refs_and_reject_the_wrong_document() {
        let data = framed_snapshot();
        let text = render(&data, &json!({"frame":"f1"})).unwrap();
        assert!(text.contains("- row \"A001 待审核\" [ref=f1e2]"));
        assert!(text.contains("frame f2 parent=f1"));
        assert!(!text.contains("Other frame target"));
        assert!(!text.contains("Nested target"));
        let root = render(&data, &json!({"root":"f1e1"})).unwrap();
        assert!(root.contains("- row \"A001 待审核\" [ref=f1e2]"));
        assert!(!root.contains("Detail"));
        assert!(validate_selection(&data, &json!({"frame":"f1","root":"f1e1"})).is_ok());
        assert!(validate_selection(&data, &json!({"frame":"f1","root":"f3e1"})).is_err());
        assert!(validate_selection(&data, &json!({"frame":"f99"})).is_err());
        assert!(validate_selection(&data, &json!({"root":"e999"})).is_err());
    }

    #[test]
    fn filter_searches_collapsed_iframe_contents_and_preserves_ancestors() {
        let text = render(&framed_snapshot(), &json!({"filter":"Nested target"})).unwrap();
        assert!(text.contains("- button \"Nested target\" [ref=f2e1]"));
        assert!(text.contains("- iframe \"Orders frame\" [ref=e2] [context]:"));
        assert!(!text.contains("Other frame target"));
    }

    #[test]
    fn table_and_jsonl_preserve_states_parentage_and_escaped_business_text() {
        let data = snapshot();
        let before = data.clone();
        let table = render(&data, &json!({"view":"table"})).unwrap();
        assert!(table.contains("e3\te1\tlink\t-\t\"Help\""));
        assert!(table.contains("checked=\"mixed\""));
        let jsonl = render(&data, &json!({"view":"jsonl"})).unwrap();
        let rows: Vec<Value> = jsonl
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.first().unwrap()["type"], "snapshot");
        assert_eq!(rows.last().unwrap()["type"], "summary");
        let checkbox = rows.iter().find(|row| row["ref"] == "e4").unwrap();
        assert_eq!(checkbox["parent"], "e1");
        assert_eq!(checkbox["states"]["checked"], "mixed");
        assert_eq!(checkbox["states"]["expanded"], false);
        assert_eq!(data, before);
    }

    #[test]
    fn dom_tags_are_shown_by_default_in_all_structured_styles_and_can_be_hidden() {
        let data = json!({"result":"- textbox 热搜词 [ref=e38]",
            "tree":{"role":"fragment","tag":"body","children":[
                {"role":"generic","tag":"div","children":[
                    {"role":"textbox","tag":"textarea","ref":"e38","name":"热搜词"},
                    {"role":"generic","tag":"span","ref":"e39","name":"说明"},
                    {"role":"text","name":"正文"}]}]}});
        let before = data.clone();
        for view in ["acctree", "tree", "compact", "table", "jsonl"] {
            let shown = render(&data, &json!({"view":view})).unwrap();
            let hidden = render(&data, &json!({"view":view,"show_tag":false})).unwrap();
            if view == "jsonl" {
                let rows: Vec<Value> = shown
                    .lines()
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect();
                let textbox = rows.iter().find(|row| row["ref"] == "e38").unwrap();
                assert_eq!(textbox["tag"], "textarea");
                assert_eq!(textbox["role"], "textbox");
                assert!(rows
                    .iter()
                    .any(|row| row["tag"] == "div" && row["ref"].is_null()));
                for line in hidden.lines() {
                    let row: Value = serde_json::from_str(line).unwrap();
                    assert!(row.get("tag").is_none());
                }
            } else if view == "table" {
                assert!(shown.contains("ref  parent  role  tag  name  state"));
                assert!(shown.contains("e38\t-\ttextbox\ttextarea\t\"热搜词\""));
                assert!(hidden.contains("e38\t-\ttextbox\t\"热搜词\""));
                assert!(!hidden.contains("textarea"));
            } else {
                assert!(shown.contains("textbox <textarea> \"热搜词\""), "{shown}");
                assert!(shown.contains("generic <div>"));
                assert!(shown.contains("generic <span>"));
                assert!(hidden.contains("textbox \"热搜词\""));
                assert!(!hidden.contains("<textarea>"));
            }
            assert!(shown.contains("e38") && hidden.contains("e38"));
            assert!(!shown.contains("text <"));
        }
        let raw = render(&data, &json!({"view":"raw"})).unwrap();
        assert_eq!(
            raw,
            render(&data, &json!({"view":"raw","show_tag":false})).unwrap()
        );
        assert!(!raw.contains("<textarea>"));
        let filtered = render(&data, &json!({"filter":"textarea","show_tag":false})).unwrap();
        assert!(filtered.contains("textbox \"热搜词\" [ref=e38]"));
        assert!(!filtered.contains("说明"));
        assert_eq!(data, before);
    }

    #[test]
    fn dom_tags_survive_iframe_root_selection_without_changing_refs() {
        let mut data = framed_snapshot();
        data["tree"]["children"][1]["children"][0]["children"][0]["children"][0]["tag"] =
            json!("tr");
        let text = render(&data, &json!({"frame":"f1","root":"f1e2"})).unwrap();
        assert!(text.contains("row <tr> \"A001 待审核\" [ref=f1e2]"));
    }

    #[test]
    fn output_budget_bounds_all_styles_and_jsonl_paging_never_splits_records() {
        let mut data = framed_snapshot();
        data["tree"]["children"] = json!((0..100)
            .map(|i| json!({"ref":format!("e{i}"),"role":"button",
            "name":format!("记录{i} ") + &"长名称\\\"\n".repeat(200)}))
            .collect::<Vec<_>>());
        data["frames"] = json!([]);
        let before = data.clone();
        for view in ["acctree", "compact", "table", "jsonl", "tree", "raw"] {
            data["result"] = json!("x".repeat(20_000));
            for budget in [1024, 4096, 10_000] {
                let text = render(&data, &json!({"view":view,"max_chars":budget})).unwrap();
                assert!(
                    text.chars().count() <= budget,
                    "{view} exceeded {budget}: {}",
                    text.chars().count()
                );
                assert!(text.contains(if view == "jsonl" {
                    "\"partial\":true"
                } else {
                    "部分显示"
                }));
                if view == "jsonl" {
                    for line in text.lines() {
                        serde_json::from_str::<Value>(line).unwrap();
                    }
                }
            }
        }
        data.as_object_mut().unwrap().remove("result");
        assert_eq!(data, before);
        let mut offset = 0;
        let mut references = Vec::new();
        loop {
            let text = render(
                &data,
                &json!({"view":"jsonl","max_chars":4096,"limit":7,"offset":offset}),
            )
            .unwrap();
            let rows: Vec<Value> = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            references.extend(
                rows.iter()
                    .filter_map(|row| row["ref"].as_str().map(str::to_owned)),
            );
            match rows.last().unwrap()["next_offset"].as_u64() {
                Some(next) => {
                    assert!(next > offset);
                    offset = next;
                }
                None => break,
            }
        }
        assert_eq!(
            references,
            (0..100).map(|i| format!("e{i}")).collect::<Vec<_>>()
        );
    }

    #[test]
    fn deep_regions_are_expandable_and_full_disables_name_clipping() {
        let mut node = json!({"ref":"e10","role":"text","name":"业务状态".repeat(100)});
        for depth in (0..10).rev() {
            node = json!({"ref":format!("e{depth}"),"role":"group","children":[node]});
        }
        let data = json!({"tree":node});
        let overview = render(&data, &json!({})).unwrap();
        assert!(overview.contains("collapsed_children="));
        assert!(!overview.contains("业务状态"));
        assert!(render(&data, &json!({"root":"e6"}))
            .unwrap()
            .contains("text_truncated"));
        assert!(render(&data, &json!({"full":true}))
            .unwrap()
            .contains(&"业务状态".repeat(100)));
    }

    fn snapshot() -> Value {
        json!({"tree":{"role":"fragment","children":[
            {"role":"generic","ref":"e1","name":"","children":[
                {"role":"heading","name":"Title","level":2,"ref":"e2","children":[
                    {"role":"text","name":"Title"}]},
                {"role":"link","name":"Help","ref":"e3","props":{"url":"https://example.com/help"}},
                {"role":"checkbox","name":"Toggle","ref":"e4",
                    "states":{"checked":"mixed","expanded":false},"cursor":"pointer"}
            ]}
        ]}})
    }
    #[test]
    fn tree_preserves_wrappers_refs_duplicate_text_properties_and_states() {
        let text = render(&snapshot(), &json!({"view":"tree"})).unwrap();
        for part in [
            "generic [ref=e1]",
            "heading \"Title\" [ref=e2] [level=2]",
            "text \"Title\"",
            "/url: \"https://example.com/help\"",
            "[checked=\"mixed\"]",
            "[expanded=false]",
            "[cursor=pointer]",
            "│  ",
        ] {
            assert!(text.contains(part), "missing {part}: {text}");
        }
        assert!(render_tree(&snapshot(), &json!({"view":"raw"})).is_none());
    }
    #[test]
    fn acctree_is_default_and_preserves_nested_properties_states_and_refs() {
        let data = snapshot();
        let before = data.clone();
        let text = render(&data, &json!({})).unwrap();
        assert_eq!(text, render(&data, &json!({"view":"acctree"})).unwrap());
        for part in [
            "### AccTree\n- fragment:\n  - generic [ref=e1]:",
            "    - heading \"Title\" [ref=e2] [level=2]:\n      - text \"Title\"",
            "    - link \"Help\" [ref=e3]:\n      - /url: \"https://example.com/help\"",
            "    - checkbox \"Toggle\" [ref=e4] [checked=\"mixed\"] [expanded=false] [cursor=pointer]",
        ] {
            assert!(text.contains(part), "missing {part}: {text}");
        }
        assert!(!text.contains("├─") && !text.contains("└─"));
        assert_eq!(data, before);
        let text = render(&json!({"tree":{"ref":"f1e4","role":"button","name":"a\n\"b\"","states":{"disabled":true}}}), &json!({})).unwrap();
        assert!(text.contains("- button \"a\\n\\\"b\\\"\" [ref=f1e4] [disabled]"));
    }
    #[test]
    fn full_keeps_more_than_sixty_nodes_and_long_names() {
        let name = "A".repeat(1000);
        let children: Vec<_> = (0..100)
            .map(|i| {
                json!({
                    "role":"button","ref":format!("e{i}"),"name":name
                })
            })
            .collect();
        let text = render(
            &json!({"tree":{"role":"fragment","children":children}}),
            &json!({"full":true}),
        )
        .unwrap();
        assert!(text.contains("[ref=e99]"));
        assert_eq!(text.matches(&name).count(), 100);
        assert!(!text.contains("部分显示"));
    }
    #[test]
    fn explicit_filter_retains_ancestors_and_explicit_limit_is_marked() {
        let text = render(&snapshot(), &json!({"role":"link"})).unwrap();
        assert!(text.contains("generic [ref=e1] [context]"));
        assert!(text.contains("link \"Help\""));
        assert!(!text.contains("checkbox"));
        let text = render(&snapshot(), &json!({"limit":2})).unwrap();
        assert!(text.contains("部分显示: 第 1-2 行"));
    }
    #[test]
    fn compact_keeps_hierarchy_refs_states_properties_and_escapes_names() {
        let data = snapshot();
        let before = data.clone();
        let text = render(&data, &json!({"view":"compact"})).unwrap();
        assert!(
            text.contains("  e1 generic\n    e2 heading \"Title\" level=2\n      text \"Title\"")
        );
        assert!(text.contains("e3 link \"Help\" url=\"https://example.com/help\""));
        assert!(
            text.contains("e4 checkbox \"Toggle\" checked=\"mixed\" expanded=false cursor=pointer")
        );
        assert!(!text.contains("[ref="));
        assert!(!text.contains("├─"));
        assert_eq!(data, before);
        assert!(text.len() < render(&data, &json!({"view":"tree"})).unwrap().len());
        let text = render(&json!({"tree":{"ref":"f1e4","role":"button","name":"a\n\"b\"","states":{"disabled":true}}}), &json!({"view":"compact"})).unwrap();
        assert!(text.contains("f1e4 button \"a\\n\\\"b\\\"\" disabled"));
    }
    #[test]
    fn observed_closed_shadow_is_prominent_and_missing_modes_are_not_assumed_open() {
        for (modes, expected) in [
            (json!(["open", "closed"]), "shadow-root=closed"),
            (json!(["closed", "open"]), "shadow-root=closed"),
            (json!(["open", "open"]), "shadow-root=open"),
            (Value::Null, "shadow-root=unknown"),
        ] {
            let tree = json!({"tree":{"role":"button","name":"Target","ref":"e1",
                "shadow_hosts":["outer","inner"],"shadow_modes":modes}});
            let text = render(&tree, &json!({})).unwrap();
            assert!(text.contains(expected));
            assert_eq!(
                text.contains("无法生成 XPath"),
                expected.ends_with("closed")
            );
        }
    }
}
