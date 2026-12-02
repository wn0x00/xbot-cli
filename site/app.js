(() => {
  'use strict';

  const root = document.documentElement;
  const THEME_KEY = 'xbot-docs-theme';

  // Theme management
  function preferredTheme() {
    const saved = localStorage.getItem(THEME_KEY);
    if (saved === 'light' || saved === 'dark') return saved;
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }

  function applyTheme(theme) {
    root.dataset.theme = theme;
    const btn = document.getElementById('themeToggle');
    if (btn) {
      btn.setAttribute('aria-label', theme === 'dark' ? '切换到浅色主题' : '切换到深色主题');
      btn.textContent = theme === 'dark' ? '☀ 浅色' : '☾ 深色';
    }
  }

  applyTheme(preferredTheme());

  document.getElementById('themeToggle')?.addEventListener('click', () => {
    const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
    localStorage.setItem(THEME_KEY, next);
    applyTheme(next);
  });

  // Mobile drawer
  const sidebar = document.getElementById('sidebar');
  const backdrop = document.getElementById('sidebarBackdrop');
  const menuBtn = document.getElementById('menuBtn');

  function setDrawer(open) {
    if (!sidebar || !backdrop) return;
    sidebar.classList.toggle('open', open);
    backdrop.hidden = !open;
    menuBtn?.setAttribute('aria-expanded', String(open));
  }

  menuBtn?.addEventListener('click', () => setDrawer(!sidebar?.classList.contains('open')));
  backdrop?.addEventListener('click', () => setDrawer(false));

  // Copy buttons for code blocks
  document.querySelectorAll('.copy-btn').forEach(btn => {
    btn.addEventListener('click', async () => {
      const targetId = btn.getAttribute('data-copy-target');
      const code = targetId
        ? document.getElementById(targetId)?.textContent || ''
        : btn.closest('.code-block')?.querySelector('pre')?.textContent || '';
      if (!code) return;
      try {
        await navigator.clipboard.writeText(code);
      } catch {
        const area = document.createElement('textarea');
        area.value = code;
        area.style.position = 'fixed';
        area.style.opacity = '0';
        document.body.appendChild(area);
        area.select();
        document.execCommand('copy');
        area.remove();
      }
      const prev = btn.textContent;
      btn.textContent = '已复制';
      btn.classList.add('copied');
      setTimeout(() => {
        btn.textContent = prev;
        btn.classList.remove('copied');
      }, 1600);
    });
  });

  // Scroll spy for right-hand TOC
  const tocLinks = Array.from(document.querySelectorAll('.toc-link'));
  if (tocLinks.length > 0) {
    const headings = tocLinks
      .map(link => {
        const id = decodeURIComponent((link.getAttribute('href') || '').slice(1));
        return { link, el: document.getElementById(id) };
      })
      .filter(item => item.el);

    function updateToc() {
      const y = window.scrollY + 110;
      let current = headings[0];
      for (const item of headings) {
        if (item.el.offsetTop <= y) current = item;
        else break;
      }
      tocLinks.forEach(link => link.classList.remove('active'));
      if (current) current.link.classList.add('active');
    }

    let ticking = false;
    window.addEventListener('scroll', () => {
      if (!ticking) {
        ticking = true;
        requestAnimationFrame(() => {
          updateToc();
          ticking = false;
        });
      }
    }, { passive: true });
    updateToc();
  }

  // Interactive filter for catalog pages (e.g., Open API reference)
  const filterInput = document.getElementById('catalogSearch');
  const filterMethod = document.getElementById('catalogMethod');
  const filterType = document.getElementById('catalogType');
  const filterRows = Array.from(document.querySelectorAll('[data-filter-row]'));
  const filterCount = document.getElementById('catalogCount');

  if (filterRows.length > 0 && filterInput) {
    function applyCatalogFilter() {
      const q = filterInput.value.trim().toLowerCase();
      const method = filterMethod?.value || '';
      const mutating = filterType?.value || '';
      let visible = 0;
      for (const row of filterRows) {
        const haystack = (row.getAttribute('data-search') || '').toLowerCase();
        const rowMethod = row.getAttribute('data-method') || '';
        const rowMutating = row.getAttribute('data-mutating') || '';
        const ok = (!q || haystack.includes(q))
          && (!method || rowMethod === method)
          && (!mutating || rowMutating === mutating);
        row.hidden = !ok;
        if (ok) visible += 1;
      }
      if (filterCount) {
        filterCount.textContent = `显示 ${visible} / ${filterRows.length} 项`;
      }
    }
    filterInput.addEventListener('input', applyCatalogFilter);
    filterMethod?.addEventListener('change', applyCatalogFilter);
    filterType?.addEventListener('change', applyCatalogFilter);
    applyCatalogFilter();
  }

  // Full-text Search Modal
  const searchModal = document.getElementById('searchModal');
  const searchInput = document.getElementById('searchInput');
  const searchResults = document.getElementById('searchResults');
  const searchTrigger = document.getElementById('searchTrigger');
  let searchIndex = null;
  let selectedIdx = 0;

  async function ensureIndex() {
    if (searchIndex) return searchIndex;
    const indexUrl = document.body.getAttribute('data-search-index') || 'search-index.json';
    const res = await fetch(indexUrl);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    searchIndex = await res.json();
    return searchIndex;
  }

  function escapeHtml(text) {
    return text.replace(/[&<>"']/g, ch => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
    }[ch]));
  }

  function highlight(text, terms) {
    let out = escapeHtml(text);
    for (const term of terms) {
      if (!term) continue;
      const escaped = term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      out = out.replace(new RegExp(`(${escaped})`, 'gi'), '<mark>$1</mark>');
    }
    return out;
  }

  function buildSnippet(content, terms) {
    if (!content) return '';
    const lower = content.toLowerCase();
    let idx = -1;
    for (const term of terms) {
      const pos = lower.indexOf(term);
      if (pos !== -1 && (idx === -1 || pos < idx)) idx = pos;
    }
    const start = Math.max(0, idx === -1 ? 0 : idx - 42);
    const slice = content.slice(start, start + 150).trim();
    const prefix = start > 0 ? '…' : '';
    const suffix = start + 150 < content.length ? '…' : '';
    return highlight(`${prefix}${slice}${suffix}`, terms);
  }

  function renderResults(query) {
    if (!searchResults || !searchIndex) return;
    const trimmed = query.trim().toLowerCase();
    if (!trimmed) {
      const defaults = searchIndex.slice(0, 8);
      selectedIdx = 0;
      searchResults.innerHTML = defaults.map((item, i) => `
        <a class="search-item${i === 0 ? ' selected' : ''}" href="${escapeHtml(item.href)}">
          <div class="search-item-head">
            <span class="search-item-title">${escapeHtml(item.title)}</span>
            <span class="search-item-group">${escapeHtml(item.group)}</span>
          </div>
          <div class="search-item-snippet">${escapeHtml(item.summary || item.text.slice(0, 110))}</div>
        </a>
      `).join('');
      return;
    }

    const terms = trimmed.split(/\s+/).filter(Boolean);
    const scored = [];
    for (const item of searchIndex) {
      const titleLower = item.title.toLowerCase();
      const headingLower = (item.heading || '').toLowerCase();
      const textLower = item.text.toLowerCase();
      let score = 0;
      let allMatch = true;
      for (const term of terms) {
        let hit = false;
        if (titleLower.includes(term)) { score += 12; hit = true; }
        if (headingLower.includes(term)) { score += 8; hit = true; }
        if (textLower.includes(term)) { score += 3; hit = true; }
        if (!hit) { allMatch = false; break; }
      }
      if (allMatch && score > 0) scored.push({ item, score });
    }

    scored.sort((a, b) => b.score - a.score);
    const top = scored.slice(0, 14);
    selectedIdx = 0;

    if (top.length === 0) {
      searchResults.innerHTML = `<div class="search-empty">未找到与 “${escapeHtml(query)}” 匹配的文档内容</div>`;
      return;
    }

    searchResults.innerHTML = top.map(({ item }, i) => `
      <a class="search-item${i === 0 ? ' selected' : ''}" href="${escapeHtml(item.href)}">
        <div class="search-item-head">
          <span class="search-item-title">${highlight(item.heading ? `${item.title} · ${item.heading}` : item.title, terms)}</span>
          <span class="search-item-group">${escapeHtml(item.group)}</span>
        </div>
        <div class="search-item-snippet">${buildSnippet(item.text, terms)}</div>
      </a>
    `).join('');
  }

  async function openSearch() {
    if (!searchModal || !searchInput) return;
    searchModal.hidden = false;
    searchInput.value = '';
    searchInput.focus();
    try {
      await ensureIndex();
      renderResults('');
    } catch {
      if (searchResults) {
        searchResults.innerHTML = '<div class="search-empty">本地 file:// 打开时浏览器可能限制读取搜索索引，部署到 GitHub Pages 或运行 npm run docs:preview 后即可全文检索。</div>';
      }
    }
  }

  function closeSearch() {
    if (!searchModal) return;
    searchModal.hidden = true;
  }

  searchTrigger?.addEventListener('click', openSearch);
  searchModal?.addEventListener('click', e => {
    if (e.target === searchModal) closeSearch();
  });

  searchInput?.addEventListener('input', () => renderResults(searchInput.value));
  searchInput?.addEventListener('keydown', e => {
    const items = Array.from(searchResults?.querySelectorAll('.search-item') || []);
    if (items.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectedIdx = (selectedIdx + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectedIdx = (selectedIdx - 1 + items.length) % items.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      items[selectedIdx]?.click();
      closeSearch();
      return;
    } else {
      return;
    }
    items.forEach((el, idx) => el.classList.toggle('selected', idx === selectedIdx));
    items[selectedIdx]?.scrollIntoView({ block: 'nearest' });
  });

  window.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (searchModal?.hidden) openSearch();
      else closeSearch();
    } else if (e.key === '/' && searchModal?.hidden && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement?.tagName || '')) {
      e.preventDefault();
      openSearch();
    } else if (e.key === 'Escape') {
      closeSearch();
      setDrawer(false);
    }
  });
})();
