(function () {
  let pollTimer = null;
  let pollIntervalMs = 1000;

  function setView(viewId) {
    document.querySelectorAll('.state-view').forEach((el) => el.classList.remove('active'));
    const target = document.getElementById('view-' + viewId);
    if (target) target.classList.add('active');

    document.getElementById('btn-dismiss').style.display =
      viewId === 'available' ? 'inline-flex' : 'none';
    document.getElementById('btn-download').style.display =
      viewId === 'available' ? 'inline-flex' : 'none';

    document.getElementById('btn-minimize-dl').style.display =
      viewId === 'downloading' ? 'inline-flex' : 'none';

    document.getElementById('btn-later').style.display =
      viewId === 'ready' ? 'inline-flex' : 'none';
    document.getElementById('btn-install').style.display =
      viewId === 'ready' ? 'inline-flex' : 'none';

    document.getElementById('btn-close-error').style.display =
      viewId === 'error' ? 'inline-flex' : 'none';
    document.getElementById('btn-close-idle').style.display =
      viewId === 'idle' ? 'inline-flex' : 'none';

    const hintEl = document.getElementById('footer-hint');
    if (viewId === 'downloading') {
      hintEl.textContent = 'Downloading in background...';
    } else if (viewId === 'ready') {
      hintEl.textContent = 'Your Scoreko data will be preserved.';
    } else {
      hintEl.textContent = '';
    }
  }

  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.min(sizes.length - 1, Math.max(0, Math.floor(Math.log(bytes) / Math.log(k))));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  }

  function renderMarkdown(md) {
    return window.renderUpdaterMarkdown(md, {
      headingOffset: 1,
      emptyHtml: '<h4>Release Notes</h4><p>No release notes provided.</p>',
    });
  }

  function setPollInterval(ms) {
    if (pollTimer && pollIntervalMs === ms) return;
    if (pollTimer) {
      clearInterval(pollTimer);
    }
    pollIntervalMs = ms;
    pollTimer = setInterval(syncState, pollIntervalMs);
  }

  function sendChoice(choice) {
    fetch('/api/updater/choice', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ choice }),
    }).catch(() => {});

    if (choice === 'download') {
      setView('downloading');
      setPollInterval(200);
    }

    if (choice === 'dismiss' || choice === 'later' || choice === 'close-error') {
      try {
        window.close();
      } catch {
        // ignore close failures in browser preview
      }
    }
  }

  document.getElementById('btn-download').addEventListener('click', () => sendChoice('download'));
  document.getElementById('btn-dismiss').addEventListener('click', () => sendChoice('dismiss'));
  document.getElementById('btn-minimize-dl').addEventListener('click', () => sendChoice('dismiss'));
  document.getElementById('btn-install').addEventListener('click', () => sendChoice('install'));
  document.getElementById('btn-later').addEventListener('click', () => sendChoice('later'));
  document
    .getElementById('btn-close-error')
    .addEventListener('click', () => sendChoice('close-error'));
  document.getElementById('btn-close-idle').addEventListener('click', () => sendChoice('dismiss'));

  function applyState(state, payload, progress) {
    payload = payload || {};

    const currentVer = payload.current_version
      ? (payload.current_version.startsWith('v') ? '' : 'v') + payload.current_version
      : '';
    const targetVer = payload.version
      ? (payload.version.startsWith('v') ? '' : 'v') + payload.version
      : '';

    document.getElementById('pill-current-version').textContent = currentVer;
    document.getElementById('pill-target-version').textContent = targetVer;

    if (state === 'available') {
      setPollInterval(1000);

      document.getElementById('available-title').textContent = payload.title || 'Update Available';
      document.getElementById('available-desc').textContent =
        payload.message || 'Scoreko ' + targetVer + ' is available to download.';

      const changelogEl = document.getElementById('available-changelog');
      if (changelogEl) {
        changelogEl.innerHTML = renderMarkdown(payload.release_notes);
      }

      document.getElementById('pill-arrow').style.display = 'inline';
      document.getElementById('pill-target-version').style.display = 'inline-flex';
      document.getElementById('pill-target-version').className = 'pill pill-primary';

      setView('available');
    } else if (state === 'downloading') {
      setPollInterval(200);

      const pct = Math.min(100, Math.max(0, Math.round(progress || 0)));
      document.getElementById('progress-bar').style.width = pct + '%';
      document.getElementById('progress-text').textContent = pct + '%';

      const detailEl = document.getElementById('progress-detail');
      if (payload.downloaded && payload.total) {
        detailEl.textContent =
          formatBytes(payload.downloaded) + ' of ' + formatBytes(payload.total);
      } else {
        detailEl.textContent = pct > 0 ? 'Downloading components...' : 'Connecting...';
      }

      document.getElementById('pill-arrow').style.display = 'inline';
      const pillTargetEl = document.getElementById('pill-target-version');
      pillTargetEl.style.display = 'inline-flex';
      pillTargetEl.className = 'pill pill-primary';
      const pulseDot = document.createElement('span');
      pulseDot.className = 'pulse-dot';
      pillTargetEl.replaceChildren(pulseDot, document.createTextNode(' ' + (targetVer || '')));

      setView('downloading');
    } else if (state === 'ready') {
      setPollInterval(1000);

      document.getElementById('ready-title').textContent =
        payload.title || 'Update Ready to Install';
      document.getElementById('ready-desc').textContent =
        payload.message ||
        'Scoreko will restart to complete the installation of ' + targetVer + '.';

      document.getElementById('pill-arrow').style.display = 'inline';
      document.getElementById('pill-target-version').style.display = 'inline-flex';
      document.getElementById('pill-target-version').className = 'pill pill-positive';
      document.getElementById('pill-target-version').textContent = targetVer + ' Ready';

      setView('ready');
    } else if (state === 'error') {
      setPollInterval(1000);

      document.getElementById('error-text').textContent =
        payload.message || 'Failed to download the update.';

      document.getElementById('pill-arrow').style.display = 'none';
      document.getElementById('pill-target-version').style.display = 'inline-flex';
      document.getElementById('pill-target-version').className = 'pill';
      document.getElementById('pill-target-version').textContent = 'Error';

      setView('error');
    } else if (state === 'idle' || !state) {
      setPollInterval(1000);

      document.getElementById('idle-desc').textContent =
        'Current installed version: ' + currentVer + '.';

      document.getElementById('pill-arrow').style.display = 'none';
      document.getElementById('pill-target-version').style.display = 'none';

      setView('idle');
    }
  }

  async function syncState() {
    try {
      const res = await fetch('/api/updater/state');
      if (res.ok) {
        const data = await res.json();
        applyState(data.state, data.payload, data.progress);
      }
    } catch {
      // retry on next poll tick
    }
  }

  if (
    window.__TAURI__ &&
    window.__TAURI__.event &&
    typeof window.__TAURI__.event.listen === 'function'
  ) {
    window.__TAURI__.event.listen('update-state', (event) => {
      if (event && event.payload) {
        applyState(event.payload.state, event.payload.payload, event.payload.progress);
      }
    });
    window.__TAURI__.event.listen('update-progress', (event) => {
      if (typeof event.payload === 'number') {
        const rounded = Math.min(100, Math.max(0, Math.round(event.payload)));
        document.getElementById('progress-bar').style.width = rounded + '%';
        document.getElementById('progress-text').textContent = rounded + '%';
      }
    });
  }

  syncState();
  setPollInterval(1000);
})();
