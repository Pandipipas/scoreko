(function (global) {
  let hookRegistered = false;

  function ensureDomPurifyHook() {
    if (hookRegistered || !global.DOMPurify || typeof global.DOMPurify.addHook !== 'function') {
      return;
    }
    hookRegistered = true;
    global.DOMPurify.addHook('afterSanitizeAttributes', (node) => {
      if (node.tagName !== 'A') return;
      const href = node.getAttribute('href') || '';
      if (!/^https?:\/\//i.test(href)) {
        node.removeAttribute('href');
        node.removeAttribute('target');
        node.removeAttribute('rel');
        return;
      }
      node.setAttribute('target', '_blank');
      node.setAttribute('rel', 'noopener noreferrer');
    });
  }

  function sanitizeUpdaterHtml(html) {
    if (global.DOMPurify && typeof global.DOMPurify.sanitize === 'function') {
      ensureDomPurifyHook();
      return global.DOMPurify.sanitize(html);
    }
    return String(html ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function inlineFormat(text) {
    let t = text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    t = t.replace(/`([^`]+)`/g, '<code>$1</code>');
    t = t.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    t = t.replace(/\*([^*]+)\*/g, '<em>$1</em>');
    return t;
  }

  function renderUpdaterMarkdown(md, options) {
    const opts = options || {};
    const headingOffset = Number(opts.headingOffset || 0);
    const emptyHtml = opts.emptyHtml || '';

    if (typeof md !== 'string' || !md.trim()) {
      return sanitizeUpdaterHtml(emptyHtml);
    }

    const lines = md.split('\n');
    let html = '';
    let inList = false;

    const closeList = () => {
      if (inList) {
        html += '</ul>';
        inList = false;
      }
    };

    const heading = (level, text) => {
      closeList();
      const tag = 'h' + Math.min(6, level + headingOffset);
      html += '<' + tag + '>' + inlineFormat(text) + '</' + tag + '>';
    };

    for (const rawLine of lines) {
      const line = rawLine.trim();
      if (!line) {
        closeList();
        continue;
      }

      if (line.startsWith('### ')) {
        heading(3, line.slice(4));
      } else if (line.startsWith('## ')) {
        heading(2, line.slice(3));
      } else if (line.startsWith('# ')) {
        heading(1, line.slice(2));
      } else if (line.startsWith('- ') || line.startsWith('* ')) {
        if (!inList) {
          html += '<ul>';
          inList = true;
        }
        html += '<li>' + inlineFormat(line.slice(2)) + '</li>';
      } else {
        closeList();
        html += '<p>' + inlineFormat(line) + '</p>';
      }
    }

    closeList();
    return sanitizeUpdaterHtml(html);
  }

  global.sanitizeUpdaterHtml = sanitizeUpdaterHtml;
  global.renderUpdaterMarkdown = renderUpdaterMarkdown;
})(window);
