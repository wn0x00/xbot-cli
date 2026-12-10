//! Live capture uses native ShadowBot nodes; XML storage is a separate import operation.
use super::*;

const CAPTURE: &str = include_str!("../assets/selector-capture.js");
const SCREEN: &str = include_str!("../assets/selector-screen.js");
const SCREENSHOT: &str = include_str!("../assets/selector-screenshot.js");

// Match the context margin in Studio's captured element previews, in CSS pixels.
const ELEMENT_PADDING: f64 = 32.;

fn element_clip(rect: &Value, page: &Value, content: &Value) -> Res<Value> {
    let number = |value: &Value| {
        value
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| BackendError::new("WEB_SELECTOR_SCREENSHOT", "缺少有效的截图坐标"))
    };
    let x = number(&rect["x"])? + number(&page["x"])?;
    let y = number(&rect["y"])? + number(&page["y"])?;
    let left = (x - ELEMENT_PADDING).max(0.);
    let top = (y - ELEMENT_PADDING).max(0.);
    let right = (x + number(&rect["width"])? + ELEMENT_PADDING).min(number(&content["width"])?);
    let bottom = (y + number(&rect["height"])? + ELEMENT_PADDING).min(number(&content["height"])?);
    Ok(json!({"x":left,"y":top,"width":right-left,"height":bottom-top,"scale":1}))
}

fn capture_expression(targets: &str, token: &str, scroll: bool) -> String {
    let preview = screen_expression(
        "matches",
        if scroll { "scroll" } else { "begin" },
        token,
        &json!([]),
    );
    format!("({CAPTURE})({targets},()=>{{{ENGINE_PAGE}}},matches=>{preview})")
}

fn screen_expression(targets: &str, op: &str, token: &str, rects: &Value) -> String {
    format!(
        "({SCREEN})({targets},{},{},{rects})",
        js_string(op),
        js_string(token)
    )
}

pub(super) fn capture(args: &Value, timeout: Duration) -> Res<Value> {
    let refs = args["refs"]
        .as_array()
        .filter(|r| !r.is_empty() && r.len() <= 20)
        .ok_or_else(|| BackendError::new("BAD_INPUT", "需要 1-20 个当前快照 ref"))?;
    let name = required_string(args, "name")?;
    let mode = args["locator_mode"].as_str().unwrap_or("regular");
    if !matches!(mode, "regular" | "xpath") {
        return Err(BackendError::new(
            "BAD_INPUT",
            "locator_mode 必须为 regular 或 xpath",
        ));
    }
    with_provider_at(
        None,
        request_browser(args)?.as_deref(),
        timeout,
        |provider| {
            let tab = provider.bound_tab()?;
            let mut locals = Vec::new();
            let mut context = None;
            let mut frame = Value::Null;
            for (i, value) in refs.iter().enumerate() {
                let refid = value
                    .as_str()
                    .ok_or_else(|| BackendError::new("BAD_INPUT", "ref 必须为字符串"))?;
                // All refs belong to this bound document. Check its generation
                // once; $$.must resolves every target together during capture.
                if i == 0 {
                    provider.validate_ref(tab, refid)?;
                }
                let (ctx, local, f) = provider.ref_context(tab, refid)?;
                if i > 0 && ctx != context {
                    return Err(BackendError::new(
                        "BAD_INPUT",
                        "相似元素必须在同一 iframe 文档",
                    ));
                }
                context = ctx;
                frame = f;
                locals.push(format!("$$.must({})", js_string(&local)));
            }
            let targets = format!("[{}]", locals.join(","));
            // Capture the bound tab's compositor surface without activating its
            // tab/window. Never fall back to bringToFront on background failure.
            let token = format!(
                "__xbotSelectorCapture_{}_{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            );
            let chain = provider.frame_chain(tab, &frame)?;
            let mut contexts = vec![None];
            let result = (|| {
                provider.evaluate(tab, screen_expression("[]", "begin", &token, &json!([])))?;
                let mut paths = Vec::new();
                let mut segments = Vec::new();
                for item in chain.iter().rev() {
                    let ctx = item["parent_context_id"].as_i64().map(|id| FrameContext {
                        id,
                        target: item["parent_target_id"].as_str().map(str::to_owned),
                    });
                    if !contexts.contains(&ctx) {
                        contexts.push(ctx);
                    }
                    let owner =
                        provider.selector_frame_owner(tab, item, &token, refs.len() == 1)?;
                    paths.extend(owner["path"].as_array().cloned().unwrap_or_default());
                    segments.extend(
                        owner["xpath_segments"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
                if !contexts.contains(&context) {
                    contexts.push(context.clone());
                }
                let local = provider.evaluate_in(
                    tab,
                    context.as_ref(),
                    wrap_js(&format!(
                        "return {};",
                        capture_expression(&targets, &token, refs.len() == 1)
                    )),
                )?;
                paths.extend(local["path"].as_array().cloned().unwrap_or_default());
                segments.extend(
                    local["xpath_segments"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default(),
                );
                let mut rects = local["rectangles"].clone();
                // Convert frame-local CSS pixels into top-level CSS pixels; reject scaled frames.
                for item in &chain {
                    let owner = provider.frame_owner(tab, item, false, true)?;
                    for rect in rects.as_array_mut().into_iter().flatten() {
                        rect["x"] = json!(
                            rect["x"].as_f64().unwrap_or(0.)
                                + owner["rect"]["x"].as_f64().unwrap_or(0.)
                        );
                        rect["y"] = json!(
                            rect["y"].as_f64().unwrap_or(0.)
                                + owner["rect"]["y"].as_f64().unwrap_or(0.)
                        );
                    }
                }
                let page = provider.evaluate(
                    tab,
                    "({url:location.href,title:document.title,x:scrollX,y:scrollY})".into(),
                )?;
                let metrics = provider.cdp(tab, "Page.getLayoutMetrics", json!({}))?;
                let content = metrics
                    .get("cssContentSize")
                    .unwrap_or(&metrics["contentSize"]);
                let clip = if refs.len() == 1 {
                    element_clip(&rects[0], &page, content)?
                } else {
                    json!({"x":0,"y":0,"width":content["width"],"height":content["height"],"scale":1})
                };
                let width = clip["width"].as_f64().unwrap_or(0.);
                let height = clip["height"].as_f64().unwrap_or(0.);
                if width < 1. || height < 1. || width * height > 100_000_000. {
                    return Err(BackendError::new(
                        "WEB_SELECTOR_SCREENSHOT",
                        "截图区域为空或超过 1 亿 CSS 像素，未退回可视区域截图",
                    ));
                }
                provider.evaluate(tab, screen_expression("[]", "overlay", &token, &rects))?;
                // A temporary screencast keeps hidden compositor surfaces live.
                // Its extension-side finally also runs if the CLI disconnects.
                let image =
                    provider
                        .pipe
                        .send(
                            "chrome.executeJavaScriptInBackground",
                            json!({
                                "code":format!("function(){{return ({SCREENSHOT})({tab},{clip});}}")
                            }),
                        )
                        .map_err(|error| {
                            BackendError::new("WEB_SELECTOR_SCREENSHOT", error.message)
                    .with_hint("后台元素截图失败，未切换标签页或激活窗口；先检查页面与调试会话")
                    .with_retryable(false)
                        })?;
                let data = image["data"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        BackendError::new("WEB_SELECTOR_SCREENSHOT", "浏览器未返回截图")
                    })?;
                if provider.evaluate(
                    tab,
                    format!(
                        "Boolean(window[{}]&&window[{}].overlays.length==={})",
                        js_string(&token),
                        js_string(&token),
                        rects.as_array().map_or(0, Vec::len)
                    ),
                )? != json!(true)
                {
                    return Err(BackendError::new(
                        "WEB_SELECTOR_SCREENSHOT",
                        "截图期间临时红框已超时移除，未采用该截图",
                    ));
                }
                Ok(
                    json!({"name":name,"locator_mode":mode,"path":paths,"xpath_segments":segments,
                "count":local["count"],"sample_count":refs.len(),"url":page["url"],"title":page["title"],"browser_context":provider.verified_context(tab,None),
                "screenshot_scope":if refs.len()==1 {"element"} else {"full-page"},
                "screenshot":{"format":"png","image_base64":data,"clip":clip},"success":true}),
                )
            })();
            let mut cleanup_errors = Vec::new();
            for ctx in contexts.iter().rev() {
                if let Err(error) = provider.evaluate_in(
                    tab,
                    ctx.as_ref(),
                    screen_expression("[]", "cleanup", &token, &json!([])),
                ) {
                    cleanup_errors
                        .push(json!({"context":ctx.as_ref().map(|c|c.id),"message":error.message}));
                }
            }
            if !cleanup_errors.is_empty() {
                return Err(BackendError::new("WEB_SELECTOR_CLEANUP", "截图临时状态清理未确认；页面内 45 秒兜底清理仍会执行")
                .with_data(json!({"cleanup_errors":cleanup_errors,"capture_error":result.err().map(|e| e.message)})).with_retryable(false));
            }
            let mut result = result?;
            result["borders_removed"] = json!(true);
            Ok(result)
        },
    )
}

impl Provider {
    fn selector_frame_owner(
        &mut self,
        tab: i64,
        frame: &Value,
        token: &str,
        scroll: bool,
    ) -> Res<Value> {
        let target = frame["parent_target_id"].as_str();
        let owner = self.cdp_at(
            tab,
            target,
            "DOM.getFrameOwner",
            json!({"frameId":frame["frame_id"]}),
        )?;
        let mut params = json!({"backendNodeId":owner["backendNodeId"]});
        if let Some(id) = frame["parent_context_id"].as_i64() {
            params["executionContextId"] = json!(id);
        }
        let node = self.cdp_at(tab, target, "DOM.resolveNode", params)?;
        let object = node
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(|| BackendError::new("WEB_FRAME_UNAVAILABLE", "缺少 iframe owner"))?
            .to_owned();
        let code = format!(
            "function(){{return {};}}",
            capture_expression("[this]", token, scroll)
        );
        let response = self.cdp_at(
            tab,
            target,
            "Runtime.callFunctionOn",
            json!({"objectId":object,"functionDeclaration":code,"returnByValue":true}),
        );
        let _ = self.cdp_at(
            tab,
            target,
            "Runtime.releaseObject",
            json!({"objectId":object}),
        );
        let response = response?;
        if let Some(error) = response.get("exceptionDetails") {
            return Err(BackendError::new("WEB_SELECTOR_CAPTURE", error.to_string()));
        }
        response
            .pointer("/result/value")
            .cloned()
            .ok_or_else(|| BackendError::new("WEB_SELECTOR_CAPTURE", "iframe 节点采集失败"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_screenshot_has_context_and_stays_inside_page() {
        let content = json!({"width":800,"height":1200});
        assert_eq!(
            element_clip(
                &json!({"x":100,"y":50,"width":80,"height":30}),
                &json!({"x":0,"y":400}),
                &content
            )
            .unwrap(),
            json!({"x":68.,"y":418.,"width":144.,"height":94.,"scale":1})
        );
        assert_eq!(
            element_clip(
                &json!({"x":2,"y":3,"width":790,"height":1190}),
                &json!({"x":0,"y":0}),
                &content
            )
            .unwrap(),
            json!({"x":0.,"y":0.,"width":800.,"height":1200.,"scale":1})
        );
        assert!(element_clip(&json!({}), &json!({"x":0,"y":0}), &content).is_err());
    }
}
