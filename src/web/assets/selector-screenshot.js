// Keep hidden/minimized tabs rendering for a bounded screenshot, without focus
// or visibility emulation. Cleanup runs in the extension even if the CLI exits.
(async function (tabId, clip) {
  const debugger_ = window.debuggerManager.get(tabId);
  const send = (method, commandParam = {}) => debugger_.sendCommand({method, commandParam});
  // A competing screencast must fail here: never stop one we did not start.
  await send("Page.startScreencast", {format: "jpeg", quality: 1, maxWidth: 16, maxHeight: 16});
  let timer;
  try {
    return await Promise.race([
      send("Page.captureScreenshot", {format: "png", fromSurface: true,
        captureBeyondViewport: true, clip}),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error("后台元素截图超时；未激活标签页")), 15000);
      })
    ]);
  } finally {
    clearTimeout(timer);
    await send("Page.stopScreencast");
  }
})
