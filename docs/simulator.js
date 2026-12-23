/* Veil Ultra-Minimal Screen Blackout & Live AI Agent Simulator */
(() => {
  'use strict';

  const state = {
    lang: 'zh',
    veiled: false,
  };

  const I18N = {
    zh: {
      title: '屏幕熄灭，AI 照常运行。',
      subtitle: '旁人看到的是纯黑屏幕，而 AI Agent 依然在后台正常截屏、点击与输入。',
      t1: '截取主屏画面',
      t2: '运行单元测试',
      t3: '自动点击并输入',
      black_hint: '屏幕已黑 · 鼠标移到画面上透视仍在工作的 AI',
      lens_tag: 'AI 后台运行中',
      btn_blackout: '模拟黑屏',
      btn_restore: '恢复亮屏',
      btn_download_mac: '下载 macOS (Apple Silicon)',
      btn_download_win: '下载 Windows',
      btn_download: '免费下载',
      meta_size: '仅 ~1 MB 原生应用',
    },
    en: {
      title: 'Screen goes dark. AI keeps working.',
      subtitle: 'Bystanders see a dead-black display while your AI Agent keeps capturing, clicking, and typing underneath.',
      t1: 'Capture framebuffer',
      t2: 'Run unit tests',
      t3: 'Click & type autonomously',
      black_hint: 'Display off · Hover glass to peer into live AI activity',
      lens_tag: 'AI RUNNING UNDERNEATH',
      btn_blackout: 'Simulate Blackout',
      btn_restore: 'Wake Screen',
      btn_download_mac: 'Download macOS (Apple Silicon)',
      btn_download_win: 'Download Windows',
      btn_download: 'Download Free',
      meta_size: '~1 MB native app',
    },
  };

  const ICON_MOON = `<svg viewBox="0 0 20 20" width="16" height="16" fill="none"><path d="M15.8 11.9A6.5 6.5 0 0 1 8.1 4.2a6.5 6.5 0 1 0 7.7 7.7Z" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>`;
  const ICON_SUN = `<svg viewBox="0 0 20 20" width="16" height="16" fill="none"><circle cx="10" cy="10" r="3.4" stroke="currentColor" stroke-width="1.8"/><path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>`;

  const el = {
    glass: document.getElementById('monitor-glass'),
    curtain: document.getElementById('veil-curtain'),
    lens: document.getElementById('xray-lens'),
    toggleBtn: document.getElementById('toggle-veil-btn'),
    toggleLabel: document.getElementById('toggle-veil-label'),
    toggleIcon: document.getElementById('toggle-veil-icon'),
    downloadBtn: document.getElementById('download-btn'),
    downloadLabel: document.getElementById('download-label'),
    langToggle: document.getElementById('lang-toggle'),
    cursor: document.getElementById('agent-cursor'),
    ring: document.getElementById('click-ring'),
    typed: document.getElementById('sim-typed'),
  };

  const isWin = /Win/i.test(navigator.platform || navigator.userAgent || '');
  const isMac = /Mac/i.test(navigator.platform || navigator.userAgent || '');

  const t = (key) => (I18N[state.lang] && I18N[state.lang][key]) || I18N.zh[key] || key;

  function render() {
    document.body.dataset.veiled = String(state.veiled);
    if (state.veiled) {
      el.toggleLabel.textContent = t('btn_restore');
      el.toggleIcon.innerHTML = ICON_SUN;
    } else {
      el.toggleLabel.textContent = t('btn_blackout');
      el.toggleIcon.innerHTML = ICON_MOON;
    }
  }

  function toggleVeil(forceState) {
    const next = typeof forceState === 'boolean' ? forceState : !state.veiled;
    const waking = state.veiled && !next;
    state.veiled = next;
    if (!next) {
      el.glass.classList.remove('is-peeking');
    }
    if (waking) {
      el.glass.classList.remove('is-waking');
      void el.glass.offsetWidth;
      el.glass.classList.add('is-waking');
    }
    render();
  }

  // Click button or monitor screen to toggle blackout / wake
  el.toggleBtn.addEventListener('click', () => toggleVeil());
  el.glass.addEventListener('click', () => toggleVeil());
  el.glass.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggleVeil();
    }
  });

  // Optical X-Ray Lens on hover/touch over the blacked-out glass
  const updateLens = (clientX, clientY) => {
    const rect = el.glass.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    el.curtain.style.setProperty('--lens-x', `${x}px`);
    el.curtain.style.setProperty('--lens-y', `${y}px`);
    el.lens.style.left = `${x}px`;
    el.lens.style.top = `${y}px`;
    el.glass.classList.add('is-peeking');
  };

  el.glass.addEventListener('pointermove', (e) => {
    if (!state.veiled) return;
    updateLens(e.clientX, e.clientY);
  });

  el.glass.addEventListener('pointerleave', () => {
    el.glass.classList.remove('is-peeking');
  });

  // Keyboard shortcuts: B toggles blackout, Escape wakes
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && state.veiled) {
      toggleVeil(false);
      return;
    }
    if ((e.key === 'b' || e.key === 'B') && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      toggleVeil();
    }
  });

  // Live Clock inside simulated desktop
  function updateClock() {
    const now = new Date();
    const str = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
    document.querySelectorAll('[data-live-clock]').forEach((n) => { n.textContent = str; });
  }

  // Autonomous AI Agent loop inside the simulated desktop
  const STEPS = [
    { x: 34, y: 38, cmd: 'cargo test --workspace', line: 2 },
    { x: 76, y: 34, cmd: 'capture_frame() --raw', line: 3 },
    { x: 46, y: 78, cmd: 'git status --short', line: 4 },
    { x: 28, y: 48, cmd: 'agent click (642, 318)', line: 1 },
  ];
  let stepIdx = 0;
  let typeTimer = null;

  function typeCmd(str) {
    clearInterval(typeTimer);
    let i = 0;
    el.typed.textContent = '';
    typeTimer = setInterval(() => {
      i += 1;
      el.typed.textContent = str.slice(0, i);
      if (i >= str.length) clearInterval(typeTimer);
    }, 45);
  }

  function tickAgent() {
    const s = STEPS[stepIdx % STEPS.length];
    stepIdx += 1;
    el.cursor.style.left = `${s.x}%`;
    el.cursor.style.top = `${s.y}%`;

    setTimeout(() => {
      el.ring.style.left = `${s.x}%`;
      el.ring.style.top = `${s.y}%`;
      el.ring.classList.remove('is-pop');
      void el.ring.offsetWidth;
      el.ring.classList.add('is-pop');

      document.querySelectorAll('#sim-code-pane .cl').forEach((row, idx) => {
        row.classList.toggle('is-hl', idx === s.line);
      });
      typeCmd(s.cmd);
    }, 620);
  }

  // OS-aware direct download target for Button 2
  function syncDownloadTarget() {
    if (isWin) {
      el.downloadBtn.href = 'https://github.com/afetmin/veil/releases/latest/download/Veil-Windows-x64.exe';
      el.downloadLabel.textContent = t('btn_download_win');
    } else if (isMac) {
      el.downloadBtn.href = 'https://github.com/afetmin/veil/releases/latest/download/Veil-macOS-Apple-Silicon.dmg';
      el.downloadLabel.textContent = t('btn_download_mac');
    } else {
      el.downloadBtn.href = 'https://github.com/afetmin/veil/releases/latest';
      el.downloadLabel.textContent = t('btn_download');
    }
  }

  function setLang(lang) {
    state.lang = lang;
    document.documentElement.lang = lang === 'zh' ? 'zh-CN' : 'en';
    document.title = lang === 'zh' ? 'Veil — 屏幕熄灭，AI 照常运行' : 'Veil — Screen Goes Dark. AI Keeps Working.';
    document.querySelectorAll('[data-i18n]').forEach((n) => {
      const k = n.dataset.i18n;
      if (I18N[lang][k]) n.textContent = I18N[lang][k];
    });
    el.langToggle.querySelectorAll('span').forEach((s) => {
      s.classList.toggle('is-active', s.dataset.lang === lang);
    });
    syncDownloadTarget();
    render();
  }

  el.langToggle.addEventListener('click', () => setLang(state.lang === 'zh' ? 'en' : 'zh'));

  // Boot
  setLang('zh');
  updateClock();
  setInterval(updateClock, 10000);
  tickAgent();
  setInterval(tickAgent, 3000);
})();
