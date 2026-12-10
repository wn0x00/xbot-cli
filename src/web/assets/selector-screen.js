// Temporary overlays never alter target borders, classes, or inline styles.
(function (targets, operation, token, rectangles) {
  let state = window[token];
  if (operation === "cleanup") {
    if (state) state.cleanup();
    return !window[token];
  }
  if (!state) {
    const positions = new Map();
    const root = document.documentElement;
    const gutter = {value: root.style.getPropertyValue("scrollbar-gutter"),
      priority: root.style.getPropertyPriority("scrollbar-gutter"), hadStyle: root.hasAttribute("style")};
    state = {overlays: [], positions, x: scrollX, y: scrollY};
    state.cleanup = () => {
      clearTimeout(state.timer);
      state.overlays.forEach(el => el.remove());
      if (gutter.value) root.style.setProperty("scrollbar-gutter", gutter.value, gutter.priority);
      else root.style.removeProperty("scrollbar-gutter");
      if (!gutter.hadStyle && root.getAttribute("style") === "") root.removeAttribute("style");
      for (const [el, [x, y]] of positions) if (el.isConnected) el.scrollTo({left: x, top: y, behavior: "instant"});
      window.scrollTo({left: state.x, top: state.y, behavior: "instant"});
      delete window[token];
    };
    // Also remove overlays if the CLI is killed or the bridge disconnects.
    state.timer = setTimeout(state.cleanup, 45000);
    window[token] = state;
    // Full-page CDP capture can remove the scrollbar; keep its gutter so targets
    // do not move relative to the red overlays while the screenshot is taken.
    if (!getComputedStyle(root).scrollbarGutter.includes("stable"))
      root.style.setProperty("scrollbar-gutter", "stable", "important");
  }
  for (const el of targets) for (let n = el; n; n = n.parentElement || n.getRootNode().host) {
    if (!state.positions.has(n)) state.positions.set(n, [n.scrollLeft, n.scrollTop]);
  }
  if (operation === "scroll") targets[0].scrollIntoView({block: "center", inline: "center", behavior: "instant"});
  if (operation === "overlay") for (const r of rectangles) {
    const overlay = document.createElement("div");
    const styles = {all: "initial", position: "absolute", display: "block", margin: "0", padding: "0",
      left: r.x + scrollX + "px", top: r.y + scrollY + "px", width: r.width + "px", height: r.height + "px",
      border: "2px solid rgb(255, 0, 0)", "border-radius": "4px", "box-sizing": "border-box", "pointer-events": "none", "z-index": "2147483647"};
    for (const [key, value] of Object.entries(styles)) overlay.style.setProperty(key, value, "important");
    overlay.setAttribute("data-xbot-selector-border", token);
    state.overlays.push(overlay);
    document.documentElement.appendChild(overlay);
  }
  return targets.map(el => {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    if (r.width < 1 || r.height < 1 || s.visibility !== "visible" || s.display === "none")
      throw Error("元素不可见，无法生成元素截图");
    if (window !== window.top && (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight))
      throw Error("元素超出 iframe 可视区域，无法截取完整红框");
    return {x: r.x, y: r.y, width: r.width, height: r.height};
  });
})
