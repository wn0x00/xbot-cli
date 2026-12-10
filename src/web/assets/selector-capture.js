// Runs synchronously with the bundled ShadowBot selector engine. No page clicks.
(function (targets, loadEngine, preview) {
  const keys = ["uiaDispatcher", "uiaMetadata", "uiaI18n", "uiaShadowElementCache", "Logger"];
  const saved = keys.map(key => Object.getOwnPropertyDescriptor(window, key));
  const replaceAll = Object.getOwnPropertyDescriptor(String.prototype, "replaceAll");
  const format = Object.getOwnPropertyDescriptor(String.prototype, "format");
  const uid = targets.map(el => el.getAttribute("uia-uid"));
  let expected = targets;
  function restore(object, key, descriptor) {
    if (descriptor) Object.defineProperty(object, key, descriptor);
    else delete object[key];
  }
  function check(result) {
    if (!["success", "bubbling"].includes(result.status))
      throw Error(result.error?.message || "影刀未能生成元素节点");
    return result.status === "success" ? result.result : result.route.args;
  }
  function compile(path) {
    // Same compaction as the bundled selector2XPath: skipped runs become //.
    let parts = ["", ...path.map(node => node.toXPathNode())];
    while (parts.length && parts[parts.length - 1] === "") parts.pop();
    parts = parts.filter((part, i, all) => part !== "" || all[i - 1] !== "");
    let xpath = parts.join("/");
    return xpath.startsWith("/") || xpath.startsWith("html") ? "/" + xpath : "//" + xpath;
  }
  function resolve(xpath) {
    const [first, ...tail] = xpath.split("/xbotShadowRoot");
    function query(root, expression) {
      const value = document.evaluate(expression, root, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
      return Array.from({length: value.snapshotLength}, (_, i) => value.snapshotItem(i));
    }
    let elements = query(document, first);
    for (const part of tail) elements = elements.flatMap(el => el.shadowRoot?.firstElementChild
      ? query(el.shadowRoot.firstElementChild, "./.." + part) : []);
    return elements;
  }
  function exact(path) {
    const matches = resolve(compile(path));
    return matches.length === expected.length && expected.every(el => matches.includes(el));
  }
  function strengthen(path) {
    // Native minimization can stop at contains(@href, "/") if the current page
    // has just one link. Keep business identity even when it is not needed for
    // uniqueness today. Use native attributes so regular and XPath modes agree.
    const semantic = ["data-testid", "data-test-id", "data-e2e", "data-test", "data-qa",
      "aria-label", "name", "id", "title", "alt", "placeholder", "innerText"];
    for (const node of [...path].reverse()) {
      if (node.name === "xbotShadowRoot") continue;
      for (const name of semantic) {
        const attr = node.attributes.find(attr => attr.name === name);
        if (!attr || !String(attr.value).trim() ||
            (name === "id" && /^(?:root|app|main|content|container|wrapper|page|layout|__next|__nuxt)$|^(?:[:]|react-|headlessui-|radix-|ember\d|el-id-|mui-\d|rc_select_)|[0-9a-f]{8}-[0-9a-f-]{27,}|(?:^|[-_])[0-9a-f]{8,}(?:$|[-_])|(?:^|[-_])\d{3,}$|[-_](?=[a-z0-9]{6,}$)(?=[a-z0-9]*\d)(?=[a-z0-9]*[a-z])[a-z0-9]+$/i.test(attr.value))) continue;
        const before = {required: attr.required, operator: attr.operator, selected: node.selected};
        attr.required = true;
        attr.operator = "equal";
        node.selected = true;
        if (exact(path)) return;
        attr.required = before.required;
        attr.operator = before.operator;
        node.selected = before.selected;
      }
    }
    // No shared semantic attribute (e.g. an icon-only link): prefer the full
    // stored route to a slash prefix, but only if it retains the exact set.
    for (const node of [...path].reverse()) for (const attr of node.attributes) {
      if (!["href", "src"].includes(attr.name)) continue;
      const value = targets[0].getAttribute(attr.name);
      if (!value || targets.some(el => el.getAttribute(attr.name) !== value) ||
          /^(?:#|javascript:)/i.test(value) || value.includes('"') && value.includes("'")) continue;
      const before = {value: attr.value, required: attr.required, operator: attr.operator, selected: node.selected};
      Object.assign(attr, {value, required: true, operator: "equal"});
      node.selected = true;
      if (exact(path)) return;
      Object.assign(attr, {value: before.value, required: before.required, operator: before.operator});
      node.selected = before.selected;
    }
  }
  try {
    if (!targets.length || new Set(targets).size !== targets.length || targets.some(el => !el.isConnected))
      throw Error("需要当前页面中不重复且仍然存在的元素");
    for (const el of targets) for (let root = el.getRootNode(); root?.host; root = root.host.getRootNode())
      if (root.mode !== "open") throw Error("不支持 closed Shadow Root");
    window.uiaMetadata = undefined;
    loadEngine();
    const backendId = Math.floor(Math.random() * 1000000000) + 1000000000;
    window.uiaDispatcher.frameBackendId = backendId;
    const ids = targets.map((el, i) => {
      const id = backendId + "|" + (i + 1);
      el.setAttribute("uia-uid", id);
      window.uiaShadowElementCache.set(id, el);
      return id + ":" + CSS.escape(el.localName);
    });
    const group = targets.length > 1;
    const result = check(window.uiaDispatcher.invoke(group ? "buildAiSimilarSelector" : "buildAiSelector",
      {elementId: ids[0], othersElementIds: ids.slice(1)}));
    const path = Array.isArray(result) ? result : result.path;
    if (!path?.length || path.some(node => typeof node.toXPathNode !== "function"))
      throw Error("影刀返回的常规元素路径不完整");
    // Similar selectors describe a whole group, not just the supplied samples.
    // Preserve the native group's membership when adding semantic attributes.
    if (group) {
      expected = resolve(compile(path));
      if (!targets.every(el => expected.includes(el)))
        throw Error("生成的相似定位未覆盖全部样本；请确认业务范围并重新采集");
    }
    strengthen(path);
    const xpath = compile(path);
    if (!exact(path))
      throw Error("生成的定位未精确匹配选中元素；请确认业务范围并重新采集");
    // Each capture runs in one document; the bridge joins frame-owner segments.
    const segments = [xpath];
    const nodes = path.map(node => ({name: node.name, selected: node.selected,
      isCustomNamespace: node.isCustomNamespace, attributes: node.attributes.map(attr => ({
        name: attr.name, value: attr.value, operator: attr.operator, required: attr.required}))}));
    return {path: nodes, xpath_segments: segments, count: expected.length,
      sample_count: targets.length, rectangles: preview?.(expected)};
  } finally {
    targets.forEach((el, i) => uid[i] === null ? el.removeAttribute("uia-uid") : el.setAttribute("uia-uid", uid[i]));
    keys.forEach((key, i) => restore(window, key, saved[i]));
    restore(String.prototype, "replaceAll", replaceAll);
    restore(String.prototype, "format", format);
  }
})
