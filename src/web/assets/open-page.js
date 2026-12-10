async function(url) {
  const windows = await new Promise((resolve, reject) => {
    chrome.windows.getAll({windowTypes: ["normal"]}, result => {
      const error = chrome.runtime.lastError;
      if (error) reject(Error(error.message));
      else resolve(result);
    });
  });
  // A background browser can have a live extension but no window for tabs.create.
  // Choose before creating anything; never retry a potentially successful create.
  if (!windows.length) {
    return new Promise((resolve, reject) => {
      chrome.windows.create({url, focused: true, type: "normal"}, window => {
        const error = chrome.runtime.lastError;
        if (error) reject(Error(error.message));
        else resolve(window?.tabs?.[0]);
      });
    });
  }
  return new Promise((resolve, reject) => {
    // Keep the extension's existing Manifest V3 incognito-window preference.
    const incognito = chrome.runtime.getManifest().manifest_version === 3
      && windows.find(window => window.incognito);
    const window = incognito || windows.find(window => window.focused) || windows[0];
    chrome.tabs.create({url, windowId: window.id, active: true}, tab => {
      const error = chrome.runtime.lastError;
      if (error) reject(Error(error.message));
      else resolve(tab);
    });
  });
}
