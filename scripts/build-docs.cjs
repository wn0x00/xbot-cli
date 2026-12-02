'use strict';

const {
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} = require('node:fs');
const http = require('node:http');
const { dirname, extname, join, posix, resolve } = require('node:path');

const ROOT = resolve(__dirname, '..');
const DEFAULT_OUT = join(ROOT, 'dist', 'site');
const SITE_DIR = join(ROOT, 'site');
const REPO_URL = 'https://github.com/wn0x00/xbot-cli';
const NPM_URL = 'https://www.npmjs.com/package/@guanzhu.me/xbot-cli';

function readJson(filePath) {
  return JSON.parse(readFileSync(filePath, 'utf8'));
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, ch => ({
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#39;',
  }[ch]));
}

function stripFrontmatter(md) {
  const normalized = md.replace(/^\uFEFF/, '').replace(/\r\n/g, '\n');
  if (!normalized.startsWith('---\n')) return { meta: {}, body: normalized };
  const end = normalized.indexOf('\n---\n', 4);
  if (end === -1) return { meta: {}, body: normalized };
  const rawMeta = normalized.slice(4, end);
  const meta = {};
  for (const line of rawMeta.split('\n')) {
    const idx = line.indexOf(':');
    if (idx === -1) continue;
    const key = line.slice(0, idx).trim();
    const val = line.slice(idx + 1).trim().replace(/^['"]|['"]$/g, '');
    if (key) meta[key] = val;
  }
  return { meta, body: normalized.slice(end + 5).replace(/^\n+/, '') };
}

function slugify(text, used) {
  const plain = text
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/<[^>]+>/g, '')
    .trim()
    .toLowerCase();
  let base = plain
    .replace(/[\s/\\]+/g, '-')
    .replace(/[^\p{L}\p{N}_-]+/gu, '')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '');
  if (!base) base = 'section';
  let slug = base;
  let n = 1;
  while (used.has(slug)) {
    slug = `${base}-${n}`;
    n += 1;
  }
  used.add(slug);
  return slug;
}

function stripMarkdownPlain(text) {
  return text
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/<[^>]+>/g, ' ')
    .replace(/[#>*_~|-]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function splitTableRow(line) {
  const trimmed = line.trim().replace(/^\|/, '').replace(/\|$/, '');
  const cells = [];
  let current = '';
  let inCode = false;
  for (let i = 0; i < trimmed.length; i += 1) {
    const ch = trimmed[i];
    if (ch === '\\' && i + 1 < trimmed.length && trimmed[i + 1] === '|') {
      current += '|';
      i += 1;
      continue;
    }
    if (ch === '`') {
      inCode = !inCode;
      current += ch;
      continue;
    }
    if (ch === '|' && !inCode) {
      cells.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  cells.push(current.trim());
  return cells;
}

function isTableSeparator(line) {
  const trimmed = line.trim();
  if (!trimmed.includes('-')) return false;
  const cells = splitTableRow(trimmed);
  return cells.length >= 1 && cells.every(c => /^:?-{3,}:?$/.test(c.trim()));
}

function parseTableAlignments(line) {
  return splitTableRow(line).map(cell => {
    const t = cell.trim();
    if (t.startsWith(':') && t.endsWith(':')) return 'center';
    if (t.endsWith(':')) return 'right';
    return 'left';
  });
}

function createLinkResolver(sourceRelPath, routeBySource) {
  return function resolveLink(rawHref) {
    if (!rawHref) return { href: '#', external: false };
    const trimmed = rawHref.trim();
    if (/^(https?:|mailto:)/i.test(trimmed)) {
      return { href: trimmed, external: true };
    }
    if (trimmed.startsWith('#')) {
      return { href: trimmed, external: false };
    }
    const hashIdx = trimmed.indexOf('#');
    const pathPart = hashIdx === -1 ? trimmed : trimmed.slice(0, hashIdx);
    const hashPart = hashIdx === -1 ? '' : trimmed.slice(hashIdx);
    if (!sourceRelPath) {
      return { href: trimmed, external: false };
    }
    const baseDir = posix.dirname(sourceRelPath.replace(/\\/g, '/'));
    const normalized = posix.normalize(baseDir === '.' ? pathPart : posix.join(baseDir, pathPart));
    if (routeBySource.has(normalized)) {
      return { href: `${routeBySource.get(normalized)}${hashPart}`, external: false };
    }
    if (existsSync(join(ROOT, normalized))) {
      return { href: `${REPO_URL}/blob/main/${normalized}${hashPart}`, external: true };
    }
    return { href: `${REPO_URL}/blob/main/${normalized}${hashPart}`, external: true };
  };
}

function renderInline(raw, resolveLink) {
  const tokens = [];
  const hold = html => {
    const idx = tokens.length;
    tokens.push(html);
    return `\u0000TOK${idx}\u0000`;
  };

  // Protect inline code spans first
  let s = raw.replace(/(`+)([\s\S]*?)\1/g, (_, _ticks, code) =>
    hold(`<code>${escapeHtml(code.trim())}</code>`));

  // Images
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)/g, (_, alt, src, title) => {
    const resolved = resolveLink(src);
    const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
    return hold(`<img src="${escapeHtml(resolved.href)}" alt="${escapeHtml(alt)}"${titleAttr} loading="lazy">`);
  });

  // Links (support nested brackets such as badge images [![alt](img)](url))
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)/g, (_, label, href, title) => {
    const resolved = resolveLink(href);
    const attrs = resolved.external ? ' target="_blank" rel="noopener noreferrer"' : '';
    const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
    const inner = renderInlineSimple(label);
    return hold(`<a href="${escapeHtml(resolved.href)}"${attrs}${titleAttr}>${inner}</a>`);
  });

  // Preserve simple <br> tags in inline content (e.g., GFM tables)
  s = s.replace(/<br\s*\/?>/gi, () => hold('<br>'));

  // Escape remaining raw HTML before applying emphasis
  s = escapeHtml(s);
  s = renderInlineSimple(s);

  // Restore protected tokens (twice to resolve nested badge-in-link tokens)
  for (let pass = 0; pass < 3; pass += 1) {
    s = s.replace(/\u0000TOK(\d+)\u0000/g, (_, idx) => tokens[Number(idx)]);
  }
  return s;
}

function renderInlineSimple(escaped) {
  return escaped
    .replace(/\*\*([^*\n]+?)\*\*/g, '<strong>$1</strong>')
    .replace(/__([^_\n]+?)__/g, '<strong>$1</strong>')
    .replace(/~~([^~\n]+?)~~/g, '<del>$1</del>')
    .replace(/(^|[^*\w])\*([^*\n]+?)\*(?!\*)/g, '$1<em>$2</em>');
}

function renderMarkdown(mdText, { sourceRelPath, routeBySource, stripFirstH1 = false }) {
  const { meta, body } = stripFrontmatter(mdText);
  const resolveLink = createLinkResolver(sourceRelPath, routeBySource);
  const lines = body.split('\n');
  const html = [];
  const toc = [];
  const sections = [];
  const usedSlugs = new Set();
  let firstH1Stripped = false;
  let pendingAnchorId = null;
  let currentSection = { heading: '', id: '', chunks: [] };

  function pushSection() {
    const text = stripMarkdownPlain(currentSection.chunks.join('\n'));
    if (text) {
      sections.push({
        heading: currentSection.heading,
        id: currentSection.id,
        text,
      });
    }
  }

  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Explicit HTML anchor line: <a id="foo"></a>
    const anchorMatch = trimmed.match(/^<a\s+id=["']([^"']+)["']\s*><\/a>$/i);
    if (anchorMatch) {
      pendingAnchorId = anchorMatch[1];
      usedSlugs.add(pendingAnchorId);
      i += 1;
      continue;
    }

    // Fenced code blocks
    const fenceMatch = trimmed.match(/^(`{3,}|~{3,})\s*([^\s`]*)/);
    if (fenceMatch) {
      const fence = fenceMatch[1];
      const lang = fenceMatch[2] || 'text';
      const codeLines = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith(fence)) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1;
      const codeText = codeLines.join('\n');
      currentSection.chunks.push(codeText);
      html.push(
        `<div class="code-block">` +
        `<div class="code-header"><span class="code-lang">${escapeHtml(lang)}</span>` +
        `<button class="copy-btn" type="button">复制</button></div>` +
        `<pre><code>${escapeHtml(codeText)}</code></pre></div>`,
      );
      continue;
    }

    // Horizontal rule
    if (/^(?:-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      html.push('<hr>');
      i += 1;
      continue;
    }

    // ATX Headings
    const headingMatch = line.match(/^(#{1,6})\s+(.+?)\s*#*\s*$/);
    if (headingMatch) {
      const depth = headingMatch[1].length;
      const rawTitle = headingMatch[2];
      const plainTitle = stripMarkdownPlain(rawTitle);
      if (depth === 1 && stripFirstH1 && !firstH1Stripped) {
        firstH1Stripped = true;
        pendingAnchorId = null;
        i += 1;
        continue;
      }
      const id = pendingAnchorId || slugify(plainTitle, usedSlugs);
      pendingAnchorId = null;
      if (depth === 2 || depth === 3) {
        toc.push({ depth, id, text: plainTitle });
      }
      if (depth <= 2) {
        pushSection();
        currentSection = { heading: plainTitle, id, chunks: [] };
      } else {
        currentSection.chunks.push(plainTitle);
      }
      const renderedTitle = renderInline(rawTitle, resolveLink);
      const anchorLink = depth >= 2 ? `<a class="heading-anchor" href="#${escapeHtml(id)}" aria-label="锚点">#</a>` : '';
      html.push(`<h${depth} id="${escapeHtml(id)}">${renderedTitle}${anchorLink}</h${depth}>`);
      i += 1;
      continue;
    }

    // Flush dangling anchor if not followed by a heading
    if (pendingAnchorId) {
      html.push(`<span id="${escapeHtml(pendingAnchorId)}"></span>`);
      pendingAnchorId = null;
    }

    // GFM Table
    if (line.includes('|') && i + 1 < lines.length && isTableSeparator(lines[i + 1])) {
      const headers = splitTableRow(line);
      const aligns = parseTableAlignments(lines[i + 1]);
      i += 2;
      const rows = [];
      while (i < lines.length && lines[i].trim() && lines[i].includes('|')) {
        rows.push(splitTableRow(lines[i]));
        i += 1;
      }
      currentSection.chunks.push(headers.join(' '));
      for (const r of rows) currentSection.chunks.push(r.join(' '));
      const headHtml = headers
        .map((cell, idx) => `<th style="text-align:${aligns[idx] || 'left'}">${renderInline(cell, resolveLink)}</th>`)
        .join('');
      const bodyHtml = rows
        .map(row => `<tr>${headers.map((_, idx) =>
          `<td style="text-align:${aligns[idx] || 'left'}">${renderInline(row[idx] || '', resolveLink)}</td>`).join('')}</tr>`)
        .join('');
      html.push(`<div class="table-wrap"><table><thead><tr>${headHtml}</tr></thead><tbody>${bodyHtml}</tbody></table></div>`);
      continue;
    }

    // Blockquote / GitHub Alert
    if (trimmed.startsWith('>')) {
      const quoteLines = [];
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        quoteLines.push(lines[i].trim().replace(/^>\s?/, ''));
        i += 1;
      }
      currentSection.chunks.push(quoteLines.join(' '));
      const alertMatch = quoteLines[0]?.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]$/i);
      if (alertMatch) {
        const kind = alertMatch[1].toUpperCase();
        const kindMap = {
          NOTE: { cls: '', label: '说明' },
          TIP: { cls: '', label: '提示' },
          IMPORTANT: { cls: '', label: '重要' },
          WARNING: { cls: 'warn', label: '注意' },
          CAUTION: { cls: 'danger', label: '警告' },
        };
        const info = kindMap[kind] || kindMap.NOTE;
        const inner = quoteLines.slice(1).join('\n').trim();
        html.push(
          `<div class="callout ${info.cls}"><div class="callout-title">${info.label}</div>` +
          `<p>${renderInline(inner, resolveLink)}</p></div>`,
        );
      } else {
        const inner = quoteLines.join('\n').split(/\n{2,}/)
          .map(p => `<p>${renderInline(p.replace(/\n/g, ' '), resolveLink)}</p>`)
          .join('');
        html.push(`<blockquote>${inner}</blockquote>`);
      }
      continue;
    }

    // Lists (unordered & ordered, supporting 1 level of nesting)
    const listMatch = line.match(/^(\s*)([-*+]|\d+\.)\s+(.+)$/);
    if (listMatch) {
      const parsed = parseList(lines, i, resolveLink, currentSection);
      html.push(parsed.html);
      i = parsed.nextIndex;
      continue;
    }

    // Paragraph
    const paraLines = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^#{1,6}\s+/.test(lines[i]) &&
      !/^(`{3,}|~{3,})/.test(lines[i].trim()) &&
      !/^>/.test(lines[i].trim()) &&
      !/^(\s*)([-*+]|\d+\.)\s+/.test(lines[i]) &&
      !/^(?:-{3,}|\*{3,}|_{3,})$/.test(lines[i].trim()) &&
      !/^<a\s+id=["']([^"']+)["']\s*><\/a>$/i.test(lines[i].trim()) &&
      !(lines[i].includes('|') && i + 1 < lines.length && isTableSeparator(lines[i + 1]))
    ) {
      paraLines.push(lines[i].trim());
      i += 1;
    }
    const paraText = paraLines.join(' ');
    currentSection.chunks.push(paraText);
    html.push(`<p>${renderInline(paraText, resolveLink)}</p>`);
  }

  pushSection();
  return { meta, html: html.join('\n'), toc, sections };
}

function parseList(lines, startIndex, resolveLink, currentSection) {
  const firstMatch = lines[startIndex].match(/^(\s*)([-*+]|\d+\.)\s+(.+)$/);
  const baseIndent = firstMatch[1].length;
  const ordered = /^\d+\.$/.test(firstMatch[2]);
  const tag = ordered ? 'ol' : 'ul';
  const items = [];
  let i = startIndex;

  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      // Allow single blank line between loose list items if next line continues same list
      if (i + 1 < lines.length) {
        const nextMatch = lines[i + 1].match(/^(\s*)([-*+]|\d+\.)\s+(.+)$/);
        if (nextMatch && nextMatch[1].length >= baseIndent) {
          i += 1;
          continue;
        }
      }
      break;
    }
    const match = line.match(/^(\s*)([-*+]|\d+\.)\s+(.+)$/);
    if (!match) {
      // Continuation line indented under previous item
      if (items.length > 0 && line.match(/^\s{2,}/)) {
        const cont = line.trim();
        currentSection.chunks.push(cont);
        items[items.length - 1].parts.push(` ${renderInline(cont, resolveLink)}`);
        i += 1;
        continue;
      }
      break;
    }
    const indent = match[1].length;
    if (indent < baseIndent) break;
    if (indent > baseIndent && items.length > 0) {
      const nested = parseList(lines, i, resolveLink, currentSection);
      items[items.length - 1].children.push(nested.html);
      i = nested.nextIndex;
      continue;
    }
    const itemOrdered = /^\d+\.$/.test(match[2]);
    if (itemOrdered !== ordered) break;
    currentSection.chunks.push(match[3]);
    items.push({ parts: [renderInline(match[3], resolveLink)], children: [] });
    i += 1;
  }

  const inner = items
    .map(item => `<li>${item.parts.join('')}${item.children.join('')}</li>`)
    .join('');
  return { html: `<${tag}>${inner}</${tag}>`, nextIndex: i };
}

function loadOapiEndpoints() {
  const oapiRsPath = join(ROOT, 'src', 'oapi.rs');
  const catalogPath = join(ROOT, 'docs', 'platform-api-reference.json');
  if (!existsSync(oapiRsPath) || !existsSync(catalogPath)) return [];
  const oapiRs = readFileSync(oapiRsPath, 'utf8');
  const catalog = readJson(catalogPath);
  const docsById = new Map((catalog.documents || []).map(doc => [doc.id, doc]));
  const blockMatch = oapiRs.match(/const ENDPOINTS:[\s\S]*?=\s*&\[([\s\S]*?)\];/);
  if (!blockMatch) return [];
  const results = [];
  const rowRe = /\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*(true|false)\s*\)/g;
  let m;
  while ((m = rowRe.exec(blockMatch[1])) !== null) {
    const [, name, id, mutatingStr] = m;
    const doc = docsById.get(id);
    if (!doc) continue;
    let method = 'POST';
    let path = '';
    for (const block of doc.blocks || []) {
      for (const row of block.rows || []) {
        if (row[0] === 'HTTP Method' && row[1]) method = String(row[1]).trim();
        if (row[0] === 'HTTP URL' && row[1]) {
          const urlStr = String(row[1]);
          const idx = urlStr.indexOf('/oapi/');
          path = (idx >= 0 ? urlStr.slice(idx) : urlStr).replace(/\{\{/g, '{').replace(/\}\}/g, '}');
        }
      }
    }
    results.push({
      name,
      group: name.split('.')[0],
      id,
      title: doc.title || name,
      url: doc.url || '',
      method,
      path,
      mutating: mutatingStr === 'true',
      deprecated: String(doc.title || '').includes('废弃'),
    });
  }
  return results;
}

function renderOapiPage(endpoints) {
  const groups = [...new Set(endpoints.map(e => e.group))];
  const toc = [
    { depth: 2, id: 'quick-start', text: '快速配置与鉴权' },
    { depth: 2, id: 'endpoints', text: `全部 ${endpoints.length} 个开放接口` },
  ];

  const rowsHtml = endpoints.map(ep => {
    const searchStr = `${ep.name} ${ep.title} ${ep.method} ${ep.path} ${ep.group}`;
    const depBadge = ep.deprecated ? ' <span class="mutating-pill write">废弃</span>' : '';
    const mutBadge = ep.mutating
      ? '<span class="mutating-pill write">写操作 · 需 --yes</span>'
      : '<span class="mutating-pill read">只读</span>';
    const docLink = ep.url
      ? `<a href="${escapeHtml(ep.url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(ep.title)}</a>`
      : escapeHtml(ep.title);
    return `<tr data-filter-row data-search="${escapeHtml(searchStr)}" data-method="${escapeHtml(ep.method)}" data-mutating="${ep.mutating ? 'write' : 'read'}">
      <td><code>${escapeHtml(ep.name)}</code>${depBadge}</td>
      <td>${docLink}</td>
      <td><span class="method-badge method-${escapeHtml(ep.method)}">${escapeHtml(ep.method)}</span></td>
      <td><code>${escapeHtml(ep.path)}</code></td>
      <td>${mutBadge}</td>
    </tr>`;
  }).join('\n');

  const html = `
<div class="callout">
  <div class="callout-title">可选企业通道</div>
  <p><code>oapi</code>（别名 <code>platform</code>）用于调用影刀企业开放平台云端接口，不依赖本机 Studio；仅在明确选择使用开放平台时调用，不会在客户端离线时自动回退切换。</p>
</div>

<h2 id="quick-start">快速配置与鉴权<a class="heading-anchor" href="#quick-start" aria-label="锚点">#</a></h2>
<p>凭证支持环境变量（<code>XBOT_OAPI_ACCESS_KEY_ID</code> / <code>XBOT_OAPI_ACCESS_KEY_SECRET</code>）或本地 Windows DPAPI 加密存储，Token 过期前自动复用、过期后自动刷新。</p>
<div class="code-block">
  <div class="code-header"><span class="code-lang">powershell</span><button class="copy-btn" type="button">复制</button></div>
  <pre><code># 从 stdin 读取密钥并通过 Windows DPAPI 加密保存（密钥不进入命令行历史）
xbot-cli oapi auth login --ak &lt;AccessKeyId&gt; --sk-stdin --json
xbot-cli oapi auth status --json

# 常用友好子命令
xbot-cli oapi robot list --json
xbot-cli oapi app list --json
xbot-cli oapi job start --app &lt;appId&gt; --robot &lt;账号&gt; --yes --json

# 离线查看任意接口完整参数与文档
xbot-cli oapi api list --json
xbot-cli oapi api schema job.start --json</code></pre>
</div>

<h2 id="endpoints">全部 ${endpoints.length} 个开放接口<a class="heading-anchor" href="#endpoints" aria-label="锚点">#</a></h2>
<p>覆盖 ${groups.map(g => `<code>${escapeHtml(g)}</code>`).join('、')} 共 ${groups.length} 个接口域；支持离线通过 <code>xbot-cli oapi api call &lt;name&gt;</code> 调用。</p>

<div class="filter-bar">
  <input id="catalogSearch" class="filter-input" type="search" placeholder="按接口名、中文标题或路径筛选（例如 job、queue、/oapi/dispatch）..." aria-label="筛选开放接口">
  <select id="catalogMethod" class="filter-select" aria-label="按 HTTP 方法筛选">
    <option value="">全部方法</option>
    <option value="GET">GET</option>
    <option value="POST">POST</option>
    <option value="PATCH">PATCH</option>
  </select>
  <select id="catalogType" class="filter-select" aria-label="按读写类型筛选">
    <option value="">全部类型</option>
    <option value="read">仅只读</option>
    <option value="write">仅写操作</option>
  </select>
  <span id="catalogCount" class="filter-count"></span>
</div>

<div class="table-wrap">
  <table>
    <thead>
      <tr>
        <th>接口标识</th>
        <th>文档名称</th>
        <th>方法</th>
        <th>HTTP 路径</th>
        <th>副作用</th>
      </tr>
    </thead>
    <tbody>
      ${rowsHtml}
    </tbody>
  </table>
</div>
`;

  const sections = [
    {
      heading: '快速配置与鉴权',
      id: 'quick-start',
      text: 'oapi auth login DPAPI 加密保存 token 自动刷新 robot list app list job start',
    },
    ...endpoints.map(ep => ({
      heading: `${ep.name} · ${ep.title}`,
      id: 'endpoints',
      text: `${ep.method} ${ep.path} ${ep.mutating ? '写操作 --yes' : '只读'}`,
    })),
  ];

  return { html, toc, sections };
}

function findFlowToCodeSource() {
  const candidates = [
    'skills/xbot-activity-dev/references/xbot-visual-to-xbot.md',
    'src/sdk_assets/xbot-visual-to-xbot.md',
    'docs/xbot-visual-to-xbot.md',
  ];
  for (const rel of candidates) {
    if (existsSync(join(ROOT, rel))) return rel;
  }
  return null;
}

function renderFlowToCodePage(relPath) {
  const text = readFileSync(join(ROOT, relPath), 'utf8').replace(/\r\n/g, '\n');
  const lines = text.split('\n');
  const rows = [];
  let currentGroup = '';

  for (const line of lines) {
    const h3 = line.match(/^###\s+(\d+\.\s+.+)$/);
    if (h3) {
      currentGroup = h3[1].replace(/（\d+\s*项）$/, '').trim();
      continue;
    }
    if (!currentGroup || !line.startsWith('|')) continue;
    const cols = splitTableRow(line);
    if (cols.length < 6 || !/^\d+$/.test(cols[0])) continue;
    const [num, titleCell, fnCell, codeCell, ioCell, noteCell] = cols;
    const titleParts = titleCell.split(/<br\s*\/?>/i).map(s => s.trim()).filter(Boolean);
    const title = stripMarkdownPlain(titleParts[0] || '');
    const name = stripMarkdownPlain(titleParts[1] || '');
    const origFn = stripMarkdownPlain(fnCell);
    const codeLines = codeCell
      .split(/<br\s*\/?>/i)
      .map(s => stripMarkdownPlain(s))
      .filter(Boolean);
    const noteClean = stripMarkdownPlain(noteCell.replace(/<br\s*\/?>\s*签名：[\s\S]*$/i, ''));
    const modeMatch = noteCell.match(/\*\*([^*]+)\*\*/);
    const mode = modeMatch ? modeMatch[1].trim() : '';
    rows.push({
      num: Number(num),
      group: currentGroup,
      title,
      name,
      origFn,
      code: codeLines.join('\n'),
      io: stripMarkdownPlain(ioCell),
      mode,
      note: noteClean,
    });
  }

  const groups = [...new Set(rows.map(r => r.group))];
  const modes = [...new Set(rows.map(r => r.mode).filter(Boolean))];
  const toc = [
    { depth: 2, id: 'usage', text: '查阅与迁移约定' },
    { depth: 2, id: 'catalog', text: `全部 ${rows.length} 条指令对照` },
  ];

  const rowsHtml = rows.map(item => {
    const searchStr = `${item.group} ${item.title} ${item.name} ${item.origFn} ${item.code} ${item.mode} ${item.note}`;
    const codeHtml = item.code
      .split('\n')
      .map(line => `<code>${escapeHtml(line)}</code>`)
      .join('<br>');
    return `<tr data-filter-row data-search="${escapeHtml(searchStr)}" data-method="${escapeHtml(item.group)}" data-mutating="${escapeHtml(item.mode)}">
      <td><span class="nav-badge">${escapeHtml(item.group)}</span></td>
      <td><strong>${escapeHtml(item.title)}</strong>${item.name ? `<br><code>${escapeHtml(item.name)}</code>` : ''}</td>
      <td>${codeHtml}</td>
      <td>${escapeHtml(item.note)}</td>
    </tr>`;
  }).join('\n');

  const groupOptions = groups
    .map(g => `<option value="${escapeHtml(g)}">${escapeHtml(g)}</option>`)
    .join('');
  const modeOptions = modes
    .map(m => `<option value="${escapeHtml(m)}">${escapeHtml(m)}</option>`)
    .join('');

  const html = `
<div class="callout">
  <div class="callout-title">完整离线对照（${rows.length} 项 · ${groups.length} 组）</div>
  <p>本页自动提取自仓库文档 <a href="${REPO_URL}/blob/main/${escapeHtml(relPath)}" target="_blank" rel="noopener noreferrer"><code>${escapeHtml(relPath)}</code></a>。完整附录与 444 条公开 SDK 签名请查看源码文档或已安装 Skill 中的参考文件。</p>
</div>

<h2 id="usage">查阅与迁移约定<a class="heading-anchor" href="#usage" aria-label="锚点">#</a></h2>
<ul>
  <li>按原可视化指令 <code>name</code>（如 <code>web.get</code>）、中文标题或 <code>xbot.*</code> 写法实时检索。</li>
  <li><code>**options</code> 为需展开核对的占位参数，迁移到 CodeFlow 时需替换为具体公开签名参数，不直接透传旧字典。</li>
  <li>标为“待补接口”或“生成期”的条目请保留原指令或核对当前客户端实际 SDK 签名，不猜造方法名。</li>
</ul>

<h2 id="catalog">全部 ${rows.length} 条指令对照<a class="heading-anchor" href="#catalog" aria-label="锚点">#</a></h2>
<div class="filter-bar">
  <input id="catalogSearch" class="filter-input" type="search" placeholder="搜索指令中文名、name（如 web.get）、xbot Python 写法或备注..." aria-label="筛选可视化指令">
  <select id="catalogMethod" class="filter-select" aria-label="按分组筛选">
    <option value="">全部分组（${groups.length}）</option>
    ${groupOptions}
  </select>
  <select id="catalogType" class="filter-select" aria-label="按迁移方式筛选">
    <option value="">全部方式</option>
    ${modeOptions}
  </select>
  <span id="catalogCount" class="filter-count"></span>
</div>

<div class="table-wrap">
  <table>
    <thead>
      <tr>
        <th>分组</th>
        <th>指令名称 / name</th>
        <th>xbot / Python 写法</th>
        <th>方式与差异</th>
      </tr>
    </thead>
    <tbody>
      ${rowsHtml}
    </tbody>
  </table>
</div>
`;

  const sections = groups.map(group => {
    const inGroup = rows.filter(r => r.group === group);
    return {
      heading: `Flow 转 Code · ${group}`,
      id: 'catalog',
      text: inGroup.map(r => `${r.title} ${r.name} ${r.code}`).join(' '),
    };
  });
  return { html, toc, sections };
}

function renderHomePage(pkg, pagesCount, oapiCount) {
  const agentPrompt = [
    '请使用 xbot-cli 帮我操作影刀 RPA。步骤：',
    "1. 全局安装：npm install -g '@guanzhu.me/xbot-cli'（需要 Windows x64、Node.js 22+，且本机影刀客户端已启动登录）；",
    '2. 在我的项目目录运行 xbot-cli install --skills --json 安装三份 Skill；先读 .agents/skills/xbot-cli-doc/SKILL.md，开发指令读 xbot-activity-dev/SKILL.md，维护已有指令读 xbot-activity-fix/SKILL.md，并安排相应任务清单；',
    '3. 先运行 xbot-cli client info --json 与 xbot-cli status --json 确认客户端和当前应用，复杂操作先用 schema 与 --dry-run 核对后再执行。',
  ].join('\n');

  return `
<section class="hero">
  <div class="hero-badge-row">
    <span class="hero-pill">v${escapeHtml(pkg.version)}</span>
    <span class="hero-pill">Windows x64 · Node.js 22+</span>
    <span class="hero-pill">Rust 原生二进制</span>
  </div>
  <h1>xbot-cli 帮助文档</h1>
  <p class="hero-lead">${escapeHtml(pkg.description)}</p>
  <div class="hero-cta-row">
    <a class="btn-primary" href="getting-started.html">快速上手 →</a>
    <a class="btn-secondary" href="cli-reference.html">浏览 CLI 参考</a>
    <a class="btn-secondary" href="skill-cli-doc.html">查看内置 Skill</a>
    <a class="btn-secondary" href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub 仓库</a>
  </div>

  <div class="code-block">
    <div class="code-header"><span class="code-lang">powershell · 一行安装</span><button class="copy-btn" type="button">复制</button></div>
    <pre><code>npm install -g '@guanzhu.me/xbot-cli'
xbot-cli version
xbot-cli install --skills --json</code></pre>
  </div>
</section>

<h2>核心能力导航</h2>
<div class="home-grid">
  <a class="feature-card" href="cli-reference.html">
    <span class="feature-tag">app / flow / task</span>
    <h3>应用与流程全生命周期</h3>
    <p>兼容影刀 6.3 Legacy MCP 与 6.4 Copilot MCP，支持应用查询/打开/保存/sync/发布、CodeFlow 与 VisualFlow 读写、静态检查与运行。</p>
  </a>
  <a class="feature-card" href="flow-parameters.html">
    <span class="feature-tag">flow params</span>
    <h3>流程 In/Out 参数管理</h3>
    <p>自动识别 6.4 原生参数接口与 6.3 元数据适配器，支持只读提取本机类型目录、批量 upsert/remove 与离线 dry-run 预览。</p>
  </a>
  <a class="feature-card" href="cli-reference.html">
    <span class="feature-tag">web / browser</span>
    <h3>Web 浏览器自动化</h3>
    <p>通过 Chrome Bridge 命名管道驱动 Chrome、Edge、360 及自定义浏览器，支持快照、ref 交互、XPath 与等价影刀 Python 代码生成。</p>
  </a>
  <a class="feature-card" href="windows-native.html">
    <span class="feature-tag">win32</span>
    <h3>Windows 原生 UIA 自动化</h3>
    <p>窗口搜索、企微/影刀原生组件元素树激活、受控预算的 UIA 快照以及基于 snapshot ref 校验的实时控件操作。</p>
  </a>
  <a class="feature-card" href="oapi-reference.html">
    <span class="feature-tag">oapi · ${oapiCount} APIs</span>
    <h3>企业开放平台 Open API</h3>
    <p>可选企业云端通道，DPAPI 加密保存 AccessKey 与自动刷新 Token，覆盖应用、机器人、任务调度、日志、队列与文件上传。</p>
  </a>
  <a class="feature-card" href="skill-cli-doc.html">
    <span class="feature-tag">install --skills</span>
    <h3>三份内置 Agent Skill</h3>
    <p>内置 <code>xbot-cli-doc</code>、<code>xbot-activity-dev</code>、<code>xbot-activity-fix</code>，明确 CLI 用法、开发规范与维护流程，助力任意 AI Agent 零摩擦接入。</p>
  </a>
</div>

<h2>一句话让 AI Agent 接入</h2>
<p>把下面这段提示词直接发给 Codex、Claude Code、Cursor 等任意 AI Agent，即可自动完成安装、导入 Skill 与环境探测：</p>
<div class="code-block">
  <div class="code-header"><span class="code-lang">prompt · 复制给 AI Agent</span><button class="copy-btn" type="button">复制</button></div>
  <pre><code>${escapeHtml(agentPrompt)}</code></pre>
</div>

<h2>常用高频命令速查</h2>
<div class="table-wrap">
  <table>
    <thead>
      <tr><th>场景</th><th>推荐命令</th><th>说明</th></tr>
    </thead>
    <tbody>
      <tr><td>环境与通道诊断</td><td><code>xbot-cli client info --json</code> / <code>doctor --json</code></td><td>查看运行中影刀版本、实际 MCP provider 与通道健康状态</td></tr>
      <tr><td>离线查命令契约</td><td><code>xbot-cli help &lt;path&gt;</code> / <code>schema &lt;path&gt;</code></td><td>离线返回参数定义、副作用级别与确认要求</td></tr>
      <tr><td>应用 Python 依赖</td><td><code>xbot-cli python package list --expect-app &lt;id&gt; --json</code></td><td>管理当前应用工作区依赖，支持精确版本与 <code>--dry-run</code></td></tr>
      <tr><td>同步并关闭设计器</td><td><code>xbot-cli app sync --expect-app &lt;id&gt; --json</code></td><td>同步云端并关闭 Studio，不发布应用</td></tr>
      <tr><td>网页交互与 XPath</td><td><code>xbot-cli web snapshot --browser edge --json</code></td><td>生成页面 ref 快照，供 <code>click/fill/xpath</code> 使用</td></tr>
      <tr><td>桌面窗口与控件</td><td><code>xbot-cli win32 list --title "企业微信"</code></td><td>搜索顶层窗口 PID/HWND，随后 <code>activate</code> / <code>snapshot</code></td></tr>
    </tbody>
  </table>
</div>

<p>文档站点共收录 <strong>${pagesCount}</strong> 篇核心文档，按顶部搜索按钮或快捷键 <code>Ctrl + K</code> / <code>/</code> 即可在全部文档与开放接口中全文检索。</p>
`;
}

function buildNavItems() {
  const candidates = [
    {
      group: '开始使用',
      slug: 'index',
      title: '文档首页',
      desc: '核心能力一览、一键安装与 AI Agent 接入指南',
      type: 'home',
    },
    {
      group: '开始使用',
      slug: 'getting-started',
      title: '快速上手',
      desc: '安装环境要求、高频命令示例与 AI Agent 接入说明',
      source: 'README.md',
      type: 'markdown',
    },
    {
      group: 'CLI 与核心参考',
      slug: 'cli-reference',
      title: 'CLI 命令参考',
      desc: 'xbot-cli 全部命令组、行为边界、输出契约与退出码参考',
      source: 'docs/cli-reference.md',
      type: 'markdown',
    },
    {
      group: 'CLI 与核心参考',
      slug: 'flow-parameters',
      title: '流程参数指南',
      desc: 'CodeFlow / VisualFlow In/Out 参数批量读写与 6.3/6.4 兼容说明',
      source: 'docs/flow-parameters.md',
      type: 'markdown',
    },
    {
      group: 'CLI 与核心参考',
      slug: 'windows-native',
      title: 'Windows 原生组件与激活',
      desc: '企微内置适配、ShadowBot 原生激活组件与离线/自建验证说明',
      source: 'docs/windows-native-components.md',
      type: 'markdown',
    },
    {
      group: 'CLI 与核心参考',
      slug: 'oapi-reference',
      title: '开放平台 Open API',
      desc: '影刀企业开放平台 44 个 API 的离线索引、路径与鉴权说明',
      source: 'docs/platform-api-reference.json',
      type: 'oapi',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-cli-doc',
      title: 'xbot-cli-doc 手册',
      desc: 'CLI 能力发现、输出契约、职责边界与安全操作规则',
      source: 'skills/xbot-cli-doc/SKILL.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-operations',
      title: 'CLI 操作参考',
      desc: '应用源码、参数、运行恢复、Web、Windows 与 MCP 实操命令',
      source: 'skills/xbot-cli-doc/references/operations.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-activity-dev',
      title: 'xbot-activity-dev 开发规范',
      desc: '影刀指令 / 指令集 D1–D7 开发任务清单、参数与验收规范',
      source: 'skills/xbot-activity-dev/SKILL.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-metadata',
      title: '指令文案、开关与分组元数据',
      desc: '四层元数据配置定位、修改流程与离线漂移校验规则',
      source: 'skills/xbot-activity-dev/references/metadata.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-activity-fix',
      title: 'xbot-activity-fix 维护规范',
      desc: '已有指令 F1–F7 故障排查、最小修复与恢复验证流程',
      source: 'skills/xbot-activity-fix/SKILL.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-web-repair',
      title: 'Web 定位维护',
      desc: '网页 XPath / Selector 失效诊断、兼容策略与元素维护规则',
      source: 'skills/xbot-activity-fix/references/web-repair.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'skill-windows-repair',
      title: 'Windows 定位维护',
      desc: 'Windows UIA 元素树激活、快照诊断与控件兼容修复规则',
      source: 'skills/xbot-activity-fix/references/windows-repair.md',
      type: 'markdown',
    },
    {
      group: '内置 Agent Skill',
      slug: 'flow-to-code',
      title: 'Flow 转 xbot Python 对照',
      desc: '可视化指令与 xbot Python SDK 对照速查索引',
      source: findFlowToCodeSource(),
      type: 'flow-to-code',
    },
    {
      group: '项目与发布',
      slug: 'releasing',
      title: '发布与验包指南',
      desc: '日常发版步骤、OIDC Trusted Publishing 与本地验包说明',
      source: 'docs/releasing.md',
      type: 'markdown',
    },
    {
      group: '项目与发布',
      slug: 'contributing',
      title: '贡献指南',
      desc: 'PR 提交约定、Conventional Commits 与本地测试要求',
      source: 'CONTRIBUTING.md',
      type: 'markdown',
    },
    {
      group: '项目与发布',
      slug: 'changelog',
      title: '变更日志',
      desc: 'xbot-cli 各版本更新记录与迁移说明',
      source: 'CHANGELOG.md',
      type: 'markdown',
    },
  ];

  return candidates.filter(page => {
    if (page.type === 'home') return true;
    return Boolean(page.source && existsSync(join(ROOT, page.source)));
  });
}

function renderSidebar(pages, activeSlug) {
  const groups = [];
  const byGroup = new Map();
  for (const page of pages) {
    if (!byGroup.has(page.group)) {
      const list = [];
      byGroup.set(page.group, list);
      groups.push({ name: page.group, list });
    }
    byGroup.get(page.group).push(page);
  }
  return groups.map(group => `
    <div class="nav-section">
      <div class="nav-title">${escapeHtml(group.name)}</div>
      <ul class="nav-list">
        ${group.list.map(page => `
          <li>
            <a class="nav-link${page.slug === activeSlug ? ' active' : ''}" href="${escapeHtml(page.slug)}.html">
              <span>${escapeHtml(page.title)}</span>
            </a>
          </li>`).join('')}
      </ul>
    </div>`).join('');
}

function renderToc(toc) {
  if (!toc || toc.length === 0) return '';
  return `
    <aside class="toc" aria-label="本页目录">
      <div class="toc-title">本页目录</div>
      <ul class="toc-list">
        ${toc.map(item => `
          <li><a class="toc-link depth-${item.depth}" href="#${escapeHtml(item.id)}">${escapeHtml(item.text)}</a></li>`).join('')}
      </ul>
    </aside>`;
}

function renderPageShell({ pkg, page, pages, bodyHtml, toc, prevPage, nextPage }) {
  const isHome = page.type === 'home';
  const pageTitle = isHome ? `xbot-cli 文档 — 影刀 RPA 命令行工具` : `${page.title} · xbot-cli 文档`;
  const sourceLink = page.source
    ? `<a href="${REPO_URL}/blob/main/${escapeHtml(page.source)}" target="_blank" rel="noopener noreferrer">在 GitHub 上查看此页源码</a>`
    : `<a href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub 仓库</a>`;

  const prevCard = prevPage
    ? `<a class="page-nav-card prev" href="${escapeHtml(prevPage.slug)}.html"><span class="page-nav-label">← 上一篇</span><span class="page-nav-title">${escapeHtml(prevPage.title)}</span></a>`
    : '<div></div>';
  const nextCard = nextPage
    ? `<a class="page-nav-card next" href="${escapeHtml(nextPage.slug)}.html"><span class="page-nav-label">下一篇 →</span><span class="page-nav-title">${escapeHtml(nextPage.title)}</span></a>`
    : '<div></div>';

  const headerHtml = isHome ? '' : `
    <header class="doc-header">
      <div class="doc-eyebrow">${escapeHtml(page.group)}</div>
      <h1 class="doc-title">${escapeHtml(page.title)}</h1>
      ${page.desc ? `<p class="doc-desc">${escapeHtml(page.desc)}</p>` : ''}
    </header>`;

  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${escapeHtml(pageTitle)}</title>
  <meta name="description" content="${escapeHtml(page.desc || pkg.description)}">
  <link rel="icon" type="image/svg+xml" href="assets/favicon.svg">
  <link rel="stylesheet" href="assets/styles.css">
</head>
<body data-search-index="search-index.json">
  <header class="topbar">
    <div class="topbar-inner">
      <div class="brand-group">
        <button id="menuBtn" class="menu-btn" type="button" aria-label="打开导航菜单" aria-expanded="false">☰</button>
        <a class="brand" href="index.html">
          <img src="assets/favicon.svg" alt="xbot-cli">
          <span>xbot-cli</span>
        </a>
        <span class="version-pill">v${escapeHtml(pkg.version)}</span>
      </div>
      <div class="topbar-actions">
        <button id="searchTrigger" class="search-trigger" type="button" aria-label="搜索文档">
          <span>⌕</span>
          <span class="search-label">搜索文档…</span>
          <kbd>Ctrl K</kbd>
        </button>
        <button id="themeToggle" class="icon-btn" type="button" aria-label="切换主题">☾ 深色</button>
        <a class="icon-btn" href="${NPM_URL}" target="_blank" rel="noopener noreferrer">npm</a>
        <a class="icon-btn" href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
      </div>
    </div>
  </header>

  <div id="sidebarBackdrop" class="sidebar-backdrop" hidden></div>

  <div class="layout${isHome ? ' layout-home' : ''}">
    <nav id="sidebar" class="sidebar" aria-label="文档导航">
      ${renderSidebar(pages, page.slug)}
    </nav>

    <main class="content-wrap">
      <article class="content markdown">
        ${headerHtml}
        ${bodyHtml}
        ${isHome ? '' : `<nav class="page-nav" aria-label="上下篇导航">${prevCard}${nextCard}</nav>`}
        <footer class="doc-footer">
          <span>xbot-cli v${escapeHtml(pkg.version)} · MIT License</span>
          <span>${sourceLink}</span>
        </footer>
      </article>
    </main>

    ${isHome ? '' : renderToc(toc)}
  </div>

  <div id="searchModal" class="search-modal" hidden role="dialog" aria-modal="true" aria-label="全文搜索">
    <div class="search-dialog">
      <div class="search-input-wrap">
        <span>⌕</span>
        <input id="searchInput" class="search-input" type="search" placeholder="搜索命令、参数、Skill 规范、错误码或 Open API…" autocomplete="off">
        <kbd>Esc</kbd>
      </div>
      <div id="searchResults" class="search-results"></div>
    </div>
  </div>

  <script src="assets/app.js"></script>
</body>
</html>
`;
}

function buildDocs(outDir = DEFAULT_OUT) {
  const pkg = readJson(join(ROOT, 'package.json'));
  const pages = buildNavItems();
  const routeBySource = new Map();
  for (const page of pages) {
    if (page.source) {
      routeBySource.set(page.source.replace(/\\/g, '/'), `${page.slug}.html`);
    }
  }
  const oapiEndpoints = loadOapiEndpoints();

  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(join(outDir, 'assets'), { recursive: true });

  // Copy static assets
  for (const asset of ['styles.css', 'app.js', 'favicon.svg']) {
    writeFileSync(join(outDir, 'assets', asset), readFileSync(join(SITE_DIR, asset)));
  }
  writeFileSync(join(outDir, '.nojekyll'), '');

  const searchIndex = [];
  const generatedFiles = [];

  for (let idx = 0; idx < pages.length; idx += 1) {
    const page = pages[idx];
    const prevPage = idx > 0 ? pages[idx - 1] : null;
    const nextPage = idx + 1 < pages.length ? pages[idx + 1] : null;
    let bodyHtml = '';
    let toc = [];
    let sections = [];
    let desc = page.desc;

    if (page.type === 'home') {
      bodyHtml = renderHomePage(pkg, pages.length, oapiEndpoints.length);
      sections = [{
        heading: '',
        id: '',
        text: `${pkg.description} npm install @guanzhu.me/xbot-cli install --skills client info status doctor flow params web win32 oapi`,
      }];
    } else if (page.type === 'oapi') {
      const rendered = renderOapiPage(oapiEndpoints);
      bodyHtml = rendered.html;
      toc = rendered.toc;
      sections = rendered.sections;
    } else if (page.type === 'flow-to-code') {
      const rendered = renderFlowToCodePage(page.source);
      bodyHtml = rendered.html;
      toc = rendered.toc;
      sections = rendered.sections;
    } else {
      const raw = readFileSync(join(ROOT, page.source), 'utf8');
      const rendered = renderMarkdown(raw, {
        sourceRelPath: page.source,
        routeBySource,
        stripFirstH1: true,
      });
      bodyHtml = rendered.html;
      toc = rendered.toc;
      sections = rendered.sections;
      if (rendered.meta.description) desc = rendered.meta.description;
    }

    const html = renderPageShell({
      pkg,
      page: { ...page, desc },
      pages,
      bodyHtml,
      toc,
      prevPage,
      nextPage,
    });
    const fileName = `${page.slug}.html`;
    writeFileSync(join(outDir, fileName), html, 'utf8');
    generatedFiles.push(fileName);

    if (sections.length === 0) {
      searchIndex.push({
        title: page.title,
        group: page.group,
        heading: '',
        href: fileName,
        summary: desc || '',
        text: desc || page.title,
      });
    } else {
      for (const sec of sections) {
        searchIndex.push({
          title: page.title,
          group: page.group,
          heading: sec.heading,
          href: sec.id ? `${fileName}#${sec.id}` : fileName,
          summary: desc || '',
          text: sec.text.slice(0, 1200),
        });
      }
    }
  }

  writeFileSync(join(outDir, 'search-index.json'), JSON.stringify(searchIndex), 'utf8');
  return { outDir, pages: generatedFiles, searchEntries: searchIndex.length };
}

function serveSite(outDir, port = 4173) {
  const mime = {
    '.html': 'text/html; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.js': 'application/javascript; charset=utf-8',
    '.json': 'application/json; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.ico': 'image/x-icon',
  };
  const server = http.createServer((req, res) => {
    const cleanPath = decodeURIComponent((req.url || '/').split('?')[0]);
    const rel = cleanPath === '/' ? 'index.html' : cleanPath.replace(/^\/+/, '');
    const target = resolve(outDir, rel);
    if (!target.startsWith(resolve(outDir)) || !existsSync(target)) {
      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
      return;
    }
    const ext = extname(target).toLowerCase();
    res.writeHead(200, { 'Content-Type': mime[ext] || 'application/octet-stream' });
    res.end(readFileSync(target));
  });
  server.listen(port, '127.0.0.1', () => {
    console.log(`Docs preview running at http://127.0.0.1:${port}/`);
  });
}

if (require.main === module) {
  const args = process.argv.slice(2);
  let outDir = DEFAULT_OUT;
  let serve = false;
  let port = 4173;
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === '--out' && args[i + 1]) {
      outDir = resolve(args[i + 1]);
      i += 1;
    } else if (args[i] === '--serve') {
      serve = true;
      if (args[i + 1] && /^\d+$/.test(args[i + 1])) {
        port = Number(args[i + 1]);
        i += 1;
      }
    }
  }
  const result = buildDocs(outDir);
  console.log(`Built ${result.pages.length} documentation pages (${result.searchEntries} search entries) -> ${result.outDir}`);
  if (serve) serveSite(result.outDir, port);
}

module.exports = { buildDocs };
