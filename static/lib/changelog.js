(function () {
  const closeBtn = document.getElementById('closeBtn');
  if (closeBtn) {
    closeBtn.addEventListener('click', () => {
      // WebView2 blanks the page on window.close() without closing the native Tauri window
      fetch('/api/updater/choice', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ choice: 'close-changelog' }),
      }).catch(() => {});
    });
  }

  function renderFallbackMarkdown(md) {
    return window.renderUpdaterMarkdown(md, {
      headingOffset: 0,
      emptyHtml: '<p>Scoreko is up to date.</p>',
    });
  }

  function applyVersionBadge(version) {
    const pill = document.getElementById('pill-version');
    if (!pill) return;

    const clean = typeof version === 'string' ? version.trim() : '';
    if (!clean) {
      pill.style.display = 'none';
      return;
    }

    const formatted = (clean.startsWith('v') || clean.startsWith('V') ? '' : 'v') + clean;
    pill.textContent = formatted + ' Installed';
    pill.style.display = 'inline-flex';
  }

  function setContent(html) {
    const contentDiv = document.getElementById('changelogContent');
    if (contentDiv) {
      contentDiv.innerHTML = window.sanitizeUpdaterHtml(html);
    }
  }

  function applyChangelog(data) {
    if (!data) return;

    if (typeof data === 'string') {
      setContent(data);
      return;
    }

    if (data.version) {
      applyVersionBadge(data.version);
    }

    const hasNotes = typeof data.notes === 'string' && data.notes.trim().length > 0;
    const titleEl = document.getElementById('changelog-title');
    const descEl = document.getElementById('changelog-desc');

    if (!hasNotes && (!data.html || data.html === '<p>Scoreko is up to date.</p>')) {
      if (titleEl) titleEl.textContent = 'Scoreko is Up to Date';
      if (descEl) descEl.textContent = 'No pending release notes to display.';
      setContent('<p>Scoreko is up to date.</p>');
      return;
    }

    if (titleEl) titleEl.textContent = 'Scoreko Updated';
    if (descEl) {
      descEl.textContent = 'Summary of changes and improvements included in this release.';
    }

    if (data.html) {
      setContent(data.html);
    } else if (data.notes) {
      const contentDiv = document.getElementById('changelogContent');
      if (contentDiv) {
        contentDiv.innerHTML = renderFallbackMarkdown(data.notes);
      }
    }
  }

  async function fetchChangelog() {
    try {
      const res = await fetch('/api/updater/changelog');
      if (res.ok) {
        const data = await res.json();
        applyChangelog(data);
      } else {
        setContent('<p>Failed to load release notes.</p>');
      }
    } catch {
      setContent('<p>Failed to load release notes.</p>');
    }
  }

  fetchChangelog();
})();
