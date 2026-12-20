/* Shortwave frontend — vanilla ES module talking to the Tauri command layer. */

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

const tauri = window.__TAURI__;
const invoke = tauri?.core?.invoke?.bind(tauri.core);

const HEART_ICON = '<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20.5 4.7 13.6a5 5 0 0 1 0-7.2 5 5 0 0 1 7.2 0l.1.1.1-.1a5 5 0 0 1 7.2 0 5 5 0 0 1 0 7.2L12 20.5Z"/></svg>';
const PLAY_ICON = '<svg class="icon-play" viewBox="0 0 24 24" width="13" height="13" fill="currentColor" aria-hidden="true"><path d="M8 5.2c0-.9 1-1.5 1.8-1L19.2 11c.8.5.8 1.6 0 2.1L9.8 19.8c-.8.5-1.8-.1-1.8-1V5.2Z"/></svg>';
const PAUSE_ICON = '<svg class="icon-pause" viewBox="0 0 24 24" width="13" height="13" fill="currentColor" aria-hidden="true"><rect x="6.5" y="5" width="4" height="14" rx="1.3"/><rect x="13.5" y="5" width="4" height="14" rx="1.3"/></svg>';
const GLOBE_ICON = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.8 3 2.8 14 0 17M12 3.5c-2.8 3-2.8 14 0 17"/></svg>';
const SEARCH_STATE_ICON = '<svg viewBox="0 0 32 32" width="34" height="34" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="14" cy="14" r="8"/><path d="m20 20 6 6M10.5 14h7"/></svg>';
const OFFLINE_STATE_ICON = '<svg viewBox="0 0 32 32" width="34" height="34" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 23h14a5 5 0 0 0 1-9.9A8 8 0 0 0 9.2 10.6 6 6 0 0 0 9 23Z"/><path d="m6 6 20 20"/></svg>';
const RADIO_STATE_ICON = '<svg viewBox="0 0 32 32" width="34" height="34" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h22v13H5V12ZM9 12l13-7"/><circle cx="20.5" cy="18.5" r="2.5"/><path d="M9 17h5M9 21h3"/></svg>';
const LIBRARY_STATE_ICON = '<svg viewBox="0 0 32 32" width="34" height="34" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 26 7 17.4a6.3 6.3 0 0 1 0-9 6.4 6.4 0 0 1 9 0 6.4 6.4 0 0 1 9 0 6.3 6.3 0 0 1 0 9L16 26Z"/></svg>';

const TAG_LABELS = {
  '': '全球人气',
  jazz: '爵士',
  classical: '古典',
  news: '新闻',
  rock: '摇滚',
  electronic: '电子',
  lofi: 'Lo-fi',
};

const AVATAR_PALETTES = [
  ['#e88155', '#c95031'],
  ['#3b9a83', '#256a5a'],
  ['#7187c9', '#4c5ea5'],
  ['#d6a14c', '#b0732a'],
  ['#b3799b', '#8a4e72'],
  ['#5e948e', '#356b70'],
  ['#a38b62', '#786143'],
  ['#7c8f72', '#52674b'],
];

const LANGUAGE_NAMES = {
  english: '英语', chinese: '中文', spanish: '西班牙语', french: '法语', german: '德语',
  japanese: '日语', portuguese: '葡萄牙语', russian: '俄语', italian: '意大利语',
  korean: '韩语', arabic: '阿拉伯语', hindi: '印地语', dutch: '荷兰语', polish: '波兰语',
  turkish: '土耳其语', swedish: '瑞典语', greek: '希腊语', czech: '捷克语', ukrainian: '乌克兰语',
  cantonese: '粤语', mandarin: '普通话', unknown: '',
};

const state = {
  view: 'discover',
  status: { state_name: 'stopped', station: null, error: null, volume: 0.8, muted: false, recording_path: null },
  settings: null,
  library: [],
  results: [],
  searching: false,
  searchError: null,
  query: '',
  activeTag: '',
  country: '',
  language: '',
  searchSeq: 0,
  lastRenderKey: '',
  lastErrorShown: null,
  customModalOpen: false,
  customSaving: false,
  recordStartedAt: null,
  recordBusy: false,
  volumeTimer: null,
  loadingStatusTimer: null,
};

function el(tag, className = '', text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function friendlyError(error) {
  const raw = error && typeof error === 'object' && 'message' in error ? error.message : error;
  return String(raw ?? '未知错误').replace(/^Error:\s*/, '');
}

function stationName(station) {
  return station?.metadata?.name?.trim() || '未命名电台';
}

function stationUuid(station) {
  return station?.uuid || station?.metadata?.stationuuid || station?.metadata?.changeuuid || '';
}

function stationFromMetadata(meta) {
  return {
    uuid: meta.stationuuid || meta.changeuuid || '',
    is_local: false,
    metadata: meta,
    orphaned: false,
  };
}

function hashString(input) {
  let hash = 0;
  for (const char of input) hash = ((hash * 31) + char.codePointAt(0)) >>> 0;
  return hash;
}

function avatarColors(name) {
  return AVATAR_PALETTES[hashString(name) % AVATAR_PALETTES.length];
}

function avatarInitials(name) {
  const clean = name.replace(/[\[\]【】()（）]/g, ' ').trim();
  if (!clean) return 'FM';
  if (/[\u3400-\u9fff\u3040-\u30ff\uac00-\ud7af]/.test(clean)) {
    return Array.from(clean.replace(/\s+/g, '')).slice(0, 2).join('');
  }
  const words = clean.split(/\s+/).filter(Boolean);
  if (words.length >= 2) return (Array.from(words[0])[0] + Array.from(words[1])[0]).toUpperCase();
  return Array.from(words[0]).slice(0, 2).join('').toUpperCase();
}

function languageName(raw) {
  const first = String(raw || '').split(',')[0].trim().toLowerCase();
  if (!first) return '';
  if (first in LANGUAGE_NAMES) return LANGUAGE_NAMES[first];
  return first.length > 10 ? `${first.slice(0, 10)}…` : first;
}

function metaLine(station) {
  const meta = station.metadata || {};
  const parts = [];
  if (station.is_local) parts.push('自定义电台');
  if (meta.country?.trim()) parts.push(meta.country.trim());
  const lang = languageName(meta.language || meta.languagecodes);
  if (lang) parts.push(lang);
  return parts.length ? parts.join(' · ') : '全球广播';
}

function formatLine(station) {
  if (station.is_local) return '自定义 · 在线音频流';
  const meta = station.metadata || {};
  const parts = [];
  if (meta.codec?.trim()) parts.push(meta.codec.trim().toUpperCase());
  if (Number(meta.bitrate) > 0) parts.push(`${meta.bitrate} kbps`);
  return parts.length ? parts.join(' · ') : '在线广播';
}

function isFavorite(uuid) {
  return state.library.some((station) => stationUuid(station) === uuid);
}

function basename(path) {
  return String(path || '').split(/[\\/]/).pop() || '';
}

function formatDuration(totalSeconds) {
  const seconds = Math.max(0, Math.floor(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const remaining = seconds % 60;
  return `${String(minutes).padStart(2, '0')}:${String(remaining).padStart(2, '0')}`;
}

/* ── Toasts ───────────────────────────────────────────── */

function showToast(message, type = 'info', duration = 3200) {
  const stack = $('#toast-stack');
  if (!stack) return;
  while (stack.children.length >= 4) stack.firstElementChild.remove();
  const toast = el('div', `toast is-${type}`);
  toast.append(el('span', 'toast-dot'), el('span', '', message));
  stack.append(toast);
  window.setTimeout(() => {
    toast.classList.add('is-leaving');
    window.setTimeout(() => toast.remove(), 240);
  }, duration);
}

/* ── Station cards ────────────────────────────────────── */

function buildCard(station) {
  const meta = station.metadata || {};
  const uuid = stationUuid(station);
  const name = stationName(station);
  const status = state.status;
  const isCurrent = Boolean(status.station && stationUuid(status.station) === uuid && status.state_name !== 'stopped' && status.state_name !== 'error');
  const card = el('article', 'station-card');
  card.dataset.uuid = uuid;
  if (isCurrent) {
    card.classList.add('is-current');
    if (status.state_name === 'playing') card.classList.add('is-playing');
    if (status.state_name === 'loading') card.classList.add('is-loading');
  }

  const top = el('div', 'station-top');
  const avatar = el('div', 'station-avatar');
  const [from, to] = avatarColors(name);
  avatar.style.background = `linear-gradient(145deg, ${from}, ${to})`;
  avatar.append(el('span', '', avatarInitials(name)));
  const eq = el('span', 'avatar-eq');
  eq.innerHTML = '<i></i><i></i><i></i><i></i>';
  avatar.append(eq);

  const text = el('div', 'station-text');
  const title = el('div', 'station-name', name);
  title.title = name;
  const metaEl = el('div', 'station-meta');
  metaEl.innerHTML = GLOBE_ICON;
  metaEl.append(el('span', '', metaLine(station)));
  text.append(title, metaEl);

  const favorite = isFavorite(uuid);
  const favBtn = el('button', `fav-btn${favorite ? ' is-favorite' : ''}`);
  favBtn.type = 'button';
  favBtn.innerHTML = HEART_ICON;
  favBtn.title = favorite ? '从媒体库移除' : '添加到媒体库';
  favBtn.setAttribute('aria-label', favorite ? `从媒体库移除 ${name}` : `将 ${name} 添加到媒体库`);
  favBtn.setAttribute('aria-pressed', favorite ? 'true' : 'false');
  favBtn.addEventListener('click', (event) => {
    event.stopPropagation();
    toggleFavorite(station);
  });
  top.append(avatar, text, favBtn);

  const foot = el('div', 'station-foot');
  const badge = el('span', `format-badge${station.is_local ? ' is-custom' : ''}`, formatLine(station));
  badge.title = formatLine(station);
  const playBtn = el('button', 'card-play');
  playBtn.type = 'button';
  playBtn.innerHTML = `${PLAY_ICON}${PAUSE_ICON}<span class="card-spinner"></span>`;
  const playingThis = isCurrent && status.state_name === 'playing';
  playBtn.setAttribute('aria-label', `${playingThis ? '暂停' : '播放'} ${name}`);
  playBtn.title = isCurrent && status.state_name === 'loading' ? '正在连接…' : (playingThis ? '暂停' : '播放');
  playBtn.addEventListener('click', (event) => {
    event.stopPropagation();
    activateStation(station);
  });
  foot.append(badge, playBtn);

  card.append(top, foot);
  card.addEventListener('click', () => activateStation(station));
  return card;
}

function buildSkeletons(count = 6) {
  const grid = el('div', 'station-grid');
  for (let index = 0; index < count; index += 1) {
    const card = el('div', 'station-card skeleton-card');
    card.innerHTML = '<div class="station-top"><div class="sk sk-avatar"></div><div class="station-text"><div class="sk sk-line w70"></div><div class="sk sk-line w45"></div></div></div><div class="sk sk-foot"></div>';
    grid.append(card);
  }
  return grid;
}

function buildStatePanel({ icon, title, text, actions = [] }) {
  const panel = el('div', 'state-panel');
  const art = el('div', 'state-art');
  art.innerHTML = icon;
  const heading = el('h3', '', title);
  const paragraph = el('p', '', text);
  panel.append(art, heading, paragraph);
  if (actions.length) {
    const row = el('div', 'state-actions');
    for (const action of actions) {
      const button = el('button', action.className || 'secondary-btn', action.label);
      button.type = 'button';
      button.addEventListener('click', action.onClick);
      row.append(button);
    }
    panel.append(row);
  }
  return panel;
}

/* ── Discover ─────────────────────────────────────────── */

function updateResultsHeader() {
  const titleEl = $('#results-title');
  const subEl = $('#results-subtitle');
  const countEl = $('#results-count');
  let title = '全球人气电台';
  let subtitle = '由 RadioBrowser 社区成员投票选出';
  const tagLabel = TAG_LABELS[state.activeTag] || state.activeTag;
  const countryLabel = state.country ? $('#filter-country').selectedOptions[0]?.textContent : '';
  const languageLabel = state.language ? $('#filter-language').selectedOptions[0]?.textContent : '';

  if (state.query) {
    title = `“${state.query}” 的搜索结果`;
    subtitle = state.activeTag ? `风格：${tagLabel} · 按社区投票排序` : '按社区投票热度排序';
  } else if (state.activeTag) {
    title = `${tagLabel} · 精选电台`;
    subtitle = '从社区投票最高的电台开始听';
  } else if (state.country || state.language) {
    title = '筛选结果';
    subtitle = `${[countryLabel, languageLabel].filter(Boolean).join(' · ')}，按社区投票热度排序`;
  }
  if (state.searching) subtitle = '正在搜索全球电台…';
  else if (state.searchError) subtitle = '搜索遇到了一点问题';
  titleEl.textContent = title;
  subEl.textContent = subtitle;
  if (!state.searching && !state.searchError) {
    countEl.hidden = false;
    countEl.textContent = `${state.results.length} 个电台`;
  } else {
    countEl.hidden = true;
  }
}

function renderResults() {
  const area = $('#results-area');
  if (!area) return;
  area.replaceChildren();
  area.setAttribute('aria-busy', state.searching ? 'true' : 'false');
  if (state.searching) {
    area.append(buildSkeletons(6));
    return;
  }
  if (state.searchError) {
    area.append(buildStatePanel({
      icon: OFFLINE_STATE_ICON,
      title: '暂时无法连接电台目录',
      text: `${state.searchError}。请检查网络连接，或稍后重试。`,
      actions: [
        { label: '重新加载', className: 'primary-btn', onClick: () => loadDiscovery() },
        { label: '查看媒体库', className: 'secondary-btn', onClick: () => setView('library') },
      ],
    }));
    return;
  }
  if (!state.results.length) {
    area.append(buildStatePanel({
      icon: SEARCH_STATE_ICON,
      title: '没有找到匹配的电台',
      text: '试试更简短的关键词，或换一个风格、国家或语言。',
      actions: [
        { label: '浏览全球人气电台', className: 'primary-btn', onClick: () => { resetFilters(); loadDiscovery(); } },
      ],
    }));
    return;
  }
  const grid = el('div', 'station-grid');
  for (const meta of state.results) grid.append(buildCard(stationFromMetadata(meta)));
  area.append(grid);
}

async function loadDiscovery() {
  const seq = ++state.searchSeq;
  state.searching = true;
  state.searchError = null;
  state.results = [];
  renderResults();
  updateResultsHeader();
  const args = {
    query: state.query || null,
    country: state.country || null,
    tag: state.activeTag || null,
    language: state.language || null,
    limit: 24,
  };
  try {
    const result = await invoke('search_stations', args);
    if (seq !== state.searchSeq) return;
    state.results = Array.isArray(result?.stations) ? result.stations : [];
    state.searching = false;
    renderResults();
    updateResultsHeader();
  } catch (error) {
    if (seq !== state.searchSeq) return;
    state.searching = false;
    state.searchError = friendlyError(error);
    renderResults();
    updateResultsHeader();
    showToast(`搜索失败：${state.searchError}`, 'error', 5000);
  }
}

function updateChipUI() {
  for (const chip of $$('#mood-chips .chip')) {
    const active = (chip.dataset.tag || '') === state.activeTag;
    chip.classList.toggle('active', active);
    chip.setAttribute('aria-pressed', active ? 'true' : 'false');
  }
}

function resetFilters() {
  state.query = '';
  state.activeTag = '';
  state.country = '';
  state.language = '';
  $('#search-input').value = '';
  $('#filter-country').value = '';
  $('#filter-language').value = '';
  $('#search-clear').hidden = true;
  updateChipUI();
}

/* ── Library ──────────────────────────────────────────── */

function renderLibrary() {
  const area = $('#library-area');
  const count = state.library.length;
  $('#library-summary-text').textContent = `${count} 个电台`;
  const navCount = $('#nav-library-count');
  navCount.hidden = count === 0;
  navCount.textContent = String(count);
  if (!area) return;
  area.replaceChildren();
  if (!count) {
    area.append(buildStatePanel({
      icon: LIBRARY_STATE_ICON,
      title: '媒体库还是空的',
      text: '在“发现电台”里点亮心形图标收藏喜欢的电台，或者添加一个自己的音频流地址。',
      actions: [
        { label: '去发现电台', className: 'primary-btn', onClick: () => setView('discover') },
        { label: '添加自定义电台', className: 'secondary-btn', onClick: openCustomModal },
      ],
    }));
    return;
  }
  const sorted = [...state.library].sort((a, b) => stationName(a).localeCompare(stationName(b), 'zh-CN'));
  const grid = el('div', 'station-grid');
  for (const station of sorted) grid.append(buildCard(station));
  area.append(grid);
}

async function refreshLibrary() {
  try {
    const list = await invoke('list_library_stations');
    state.library = Array.isArray(list) ? list : [];
    renderLibrary();
    if (!state.searching) renderResults();
  } catch (error) {
    showToast(`读取媒体库失败：${friendlyError(error)}`, 'error', 4500);
  }
}

async function toggleFavorite(station) {
  const uuid = stationUuid(station);
  if (!uuid) {
    showToast('这个电台缺少标识，无法收藏', 'error');
    return;
  }
  try {
    let list;
    if (isFavorite(uuid)) {
      list = await invoke('remove_station_from_library', { uuid });
      showToast(`已从媒体库移除“${stationName(station)}”`);
    } else {
      list = await invoke('add_station_to_library', { station });
      showToast(`已收藏“${stationName(station)}”`, 'success');
    }
    state.library = Array.isArray(list) ? list : [];
    renderLibrary();
    if (!state.searching) renderResults();
  } catch (error) {
    showToast(`操作失败：${friendlyError(error)}`, 'error', 4500);
  }
}

/* ── Playback ─────────────────────────────────────────── */

async function playStation(station) {
  state.status = { ...state.status, state_name: 'loading', station, error: null };
  applyStatus(state.status);
  try {
    await invoke('play_station', { station });
  } catch (error) {
    showToast(`无法播放：${friendlyError(error)}`, 'error', 5000);
    await pollStatus();
  }
}

async function activateStation(station) {
  const status = state.status;
  const uuid = stationUuid(station);
  const isSame = Boolean(status.station && stationUuid(status.station) === uuid);
  try {
    if (isSame && status.state_name === 'playing') {
      await invoke('pause');
    } else if (isSame && status.state_name === 'paused') {
      await invoke('resume');
    } else if (isSame && status.state_name === 'loading') {
      return;
    } else {
      await playStation(station);
    }
  } catch (error) {
    showToast(`操作失败：${friendlyError(error)}`, 'error', 4500);
  }
}

async function togglePlayback() {
  const status = state.status;
  const station = status.station;
  if (!station || status.state_name === 'loading') return;
  try {
    if (status.state_name === 'playing') await invoke('pause');
    else if (status.state_name === 'paused') await invoke('resume');
    else await playStation(station);
  } catch (error) {
    showToast(`操作失败：${friendlyError(error)}`, 'error', 4500);
  }
}

async function stopPlayback() {
  try {
    if (state.status.recording_path) {
      const path = await invoke('stop_recording');
      state.status.recording_path = null;
      state.recordStartedAt = null;
      if (path) showToast(`录制已保存：${basename(path)}`, 'success', 4500);
    }
    await invoke('stop');
  } catch (error) {
    showToast(`停止失败：${friendlyError(error)}`, 'error', 4500);
  }
}

async function toggleMute() {
  try {
    const muted = await invoke('toggle_mute');
    state.status.muted = Boolean(muted);
    updatePlayer();
  } catch (error) {
    showToast(`无法切换静音：${friendlyError(error)}`, 'error', 4000);
  }
}

function updateVolumeUI(volume, muted) {
  const slider = $('#volume');
  const percent = Math.round(Math.max(0, Math.min(1, Number(volume) || 0)) * 100);
  if (document.activeElement !== slider) slider.value = String(percent);
  slider.style.setProperty('--val', `${percent}%`);
  const muteBtn = $('#mute-btn');
  const silent = Boolean(muted) || percent <= 1;
  muteBtn.classList.toggle('is-muted', silent);
  muteBtn.setAttribute('aria-label', muted ? '取消静音' : '静音');
  muteBtn.title = `${muted ? '取消静音' : '静音'} (M)`;
}

async function commitVolume(volume) {
  try {
    const saved = await invoke('set_volume', { volume });
    state.status.volume = Number(saved);
    updateVolumeUI(saved, state.status.muted);
  } catch (error) {
    showToast(`无法调节音量：${friendlyError(error)}`, 'error', 4000);
  }
}

/* ── Recording ────────────────────────────────────────── */

function updateRecordLabel() {
  const label = $('#record-label');
  if (!label) return;
  if (state.status.recording_path && state.recordStartedAt) {
    const seconds = (Date.now() - state.recordStartedAt) / 1000;
    label.textContent = `录制中 ${formatDuration(seconds)}`;
  } else {
    label.textContent = '录制';
  }
}

async function toggleRecording() {
  if (state.recordBusy) return;
  state.recordBusy = true;
  updatePlayer();
  try {
    if (state.status.recording_path) {
      const path = await invoke('stop_recording');
      state.status.recording_path = null;
      state.recordStartedAt = null;
      showToast(path ? `录制已保存：${basename(path)}` : '录制已停止', path ? 'success' : 'info', 5000);
    } else {
      const path = await invoke('start_recording');
      state.status.recording_path = path;
      state.recordStartedAt = Date.now();
      showToast(`开始录制：${basename(path)}`, 'info', 3500);
    }
  } catch (error) {
    showToast(`录制失败：${friendlyError(error)}`, 'error', 5500);
  } finally {
    state.recordBusy = false;
    updatePlayer();
  }
}

/* ── Status rendering ─────────────────────────────────── */

function applyStatus(status) {
  if (!status || typeof status !== 'object') return;
  const previous = state.status;
  if (status.recording_path && !previous.recording_path) state.recordStartedAt = Date.now();
  if (!status.recording_path) state.recordStartedAt = null;
  state.status = { ...status, state_name: status.state_name || 'stopped' };
  if (state.status.state_name === 'error') {
    if (state.status.error && state.status.error !== state.lastErrorShown) {
      state.lastErrorShown = state.status.error;
      showToast(`无法播放：${state.status.error}`, 'error', 6000);
    }
  } else {
    state.lastErrorShown = null;
  }
  updatePlayer();
  updateSidebar();
  const key = `${state.status.state_name}|${state.status.station ? stationUuid(state.status.station) : ''}`;
  if (key !== state.lastRenderKey) {
    state.lastRenderKey = key;
    if (!state.searching) renderResults();
    renderLibrary();
  }
  if (state.status.state_name === 'loading') {
    scheduleLoadingStatusRefresh();
  } else if (state.loadingStatusTimer !== null) {
    window.clearTimeout(state.loadingStatusTimer);
    state.loadingStatusTimer = null;
  }
}

function scheduleLoadingStatusRefresh() {
  if (state.loadingStatusTimer !== null) return;
  state.loadingStatusTimer = window.setTimeout(async () => {
    state.loadingStatusTimer = null;
    await pollStatus();
    if (state.status.state_name === 'loading') scheduleLoadingStatusRefresh();
  }, 1000);
}

function updatePlayer() {
  const status = state.status;
  const station = status.station;
  const mode = status.state_name || 'stopped';
  const player = $('.player');
  player.classList.toggle('is-playing', mode === 'playing');
  player.classList.toggle('is-error', mode === 'error');

  const art = $('#player-art');
  const initials = $('#player-art-initials');
  if (station) {
    const name = stationName(station);
    const [from, to] = avatarColors(name);
    art.style.background = `linear-gradient(145deg, ${from}, ${to})`;
    initials.textContent = avatarInitials(name);
  } else {
    art.style.background = '';
    initials.textContent = 'FM';
  }

  const titleEl = $('#now-title');
  const subEl = $('#now-subtitle');
  if (!station) {
    titleEl.textContent = '还没有播放';
    subEl.textContent = '从发现页选择一个电台开始聆听';
  } else {
    titleEl.textContent = stationName(station);
    titleEl.title = stationName(station);
    if (mode === 'playing') subEl.textContent = status.track_title || `${metaLine(station)} · 正在播放`;
    else if (mode === 'loading') subEl.textContent = '正在连接音频流…';
    else if (mode === 'paused') subEl.textContent = status.track_title ? `${status.track_title} · 已暂停` : '已暂停 · 点击播放键继续';
    else if (mode === 'error') subEl.textContent = status.error || '无法播放这个电台';
    else subEl.textContent = '已停止播放';
  }

  subEl.title = subEl.textContent;

  const playBtn = $('#play-btn');
  playBtn.disabled = !station || mode === 'loading';
  playBtn.classList.toggle('is-playing', mode === 'playing');
  playBtn.classList.toggle('is-loading', mode === 'loading');
  const playLabel = mode === 'playing' ? '暂停' : mode === 'paused' ? '继续播放' : mode === 'error' ? '重试播放' : '播放';
  playBtn.setAttribute('aria-label', playLabel);
  playBtn.title = `${playLabel} (Space)`;

  const stopBtn = $('#stop-btn');
  stopBtn.disabled = !station || mode === 'stopped';

  const recordBtn = $('#record-btn');
  const recording = Boolean(status.recording_path);
  recordBtn.disabled = state.recordBusy || !(mode === 'playing' || mode === 'paused');
  recordBtn.classList.toggle('is-recording', recording);
  recordBtn.setAttribute('aria-label', recording ? '停止录制' : '开始录制');
  recordBtn.title = recording ? '停止录制并保存 (R)' : '录制当前音频为 WAV (R)';
  updateRecordLabel();

  updateVolumeUI(status.volume ?? 0.8, status.muted);
}

function updateSidebar() {
  const status = state.status;
  const mode = status.state_name || 'stopped';
  const station = status.station;
  const card = $('.on-air-card');
  card.classList.toggle('is-live', mode === 'playing');
  const labels = { playing: 'ON AIR', loading: 'TUNING IN', paused: 'PAUSED', error: 'OFF AIR', stopped: 'ON AIR' };
  $('#sidebar-state-label').textContent = labels[mode] || 'ON AIR';
  $('#sidebar-station').textContent = station ? stationName(station) : '尚未播放';
  $('#sidebar-station').title = station ? stationName(station) : '';
  let hint = '世界很大，挑一个电台听听。';
  if (mode === 'playing') hint = status.track_title || `${metaLine(station)} · 此刻正在播放`;
  else if (mode === 'loading') hint = '正在穿过电波，连接这个电台…';
  else if (mode === 'paused') hint = '已暂停，点击播放键继续收听。';
  else if (mode === 'error') hint = '这个电台暂时无法播放，换一个试试。';
  else if (mode === 'stopped' && station) hint = '播放已停止，点击播放键可以重新收听。';
  $('#sidebar-hint').textContent = hint;
}

/* ── Settings ─────────────────────────────────────────── */

function updateSettingsVolumeUI() {
  const slider = $('#set-volume');
  const value = Number(slider.value);
  $('#set-volume-output').textContent = `${value}%`;
  slider.style.setProperty('--val', `${value}%`);
}

function fillSettingsForm() {
  if (!state.settings) return;
  $('#set-api-domain').value = state.settings.api_lookup_domain || '';
  $('#set-record-dir').value = state.settings.recording_track_directory || '';
  $('#set-volume').value = String(Math.round((state.settings.playback_volume ?? 0.8) * 100));
  $('#set-notifications').checked = Boolean(state.settings.notifications);
  updateSettingsVolumeUI();
  const statusEl = $('#settings-status');
  statusEl.textContent = '';
  statusEl.classList.remove('is-error');
}

async function saveSettings(event) {
  event.preventDefault();
  if (!state.settings) return;
  const statusEl = $('#settings-status');
  const button = $('#save-settings-btn');
  const domain = $('#set-api-domain').value.trim();
  if (/\s/.test(domain)) {
    statusEl.textContent = '域名不能包含空格';
    statusEl.classList.add('is-error');
    return;
  }
  const settings = {
    ...state.settings,
    api_lookup_domain: domain || 'all.api.radio-browser.info',
    recording_track_directory: $('#set-record-dir').value.trim(),
    playback_volume: Number($('#set-volume').value) / 100,
    notifications: $('#set-notifications').checked,
  };
  button.disabled = true;
  button.querySelector('span').textContent = '保存中…';
  statusEl.textContent = '';
  statusEl.classList.remove('is-error');
  try {
    const saved = await invoke('update_settings', { settings });
    state.settings = saved;
    fillSettingsForm();
    statusEl.textContent = '设置已保存';
    showToast('设置已保存', 'success');
  } catch (error) {
    statusEl.textContent = `保存失败：${friendlyError(error)}`;
    statusEl.classList.add('is-error');
    showToast(`保存设置失败：${friendlyError(error)}`, 'error', 5000);
  } finally {
    button.disabled = false;
    button.querySelector('span').textContent = '保存设置';
  }
}

/* ── Custom station modal ─────────────────────────────── */

function showCustomError(message) {
  const box = $('#custom-error');
  box.textContent = message;
  box.hidden = !message;
}

function openCustomModal() {
  state.customModalOpen = true;
  const modal = $('#custom-modal');
  modal.hidden = false;
  $('#custom-form').reset();
  showCustomError('');
  const button = $('#submit-custom-btn');
  button.disabled = false;
  button.querySelector('span').textContent = '添加到媒体库';
  window.setTimeout(() => $('#custom-name').focus(), 40);
}

function closeCustomModal() {
  if (state.customSaving) return;
  state.customModalOpen = false;
  $('#custom-modal').hidden = true;
  showCustomError('');
}

async function submitCustomStation(event) {
  event.preventDefault();
  if (state.customSaving) return;
  const name = $('#custom-name').value.trim();
  const url = $('#custom-url').value.trim();
  showCustomError('');
  if (!name) {
    showCustomError('请给这个电台起个名字。');
    $('#custom-name').focus();
    return;
  }
  if (!url) {
    showCustomError('请输入音频流的 URL。');
    $('#custom-url').focus();
    return;
  }
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    showCustomError('这个 URL 的格式不正确，请粘贴完整的流媒体地址。');
    $('#custom-url').focus();
    return;
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    showCustomError('仅支持 http:// 或 https:// 开头的音频流地址。');
    $('#custom-url').focus();
    return;
  }
  state.customSaving = true;
  const button = $('#submit-custom-btn');
  button.disabled = true;
  button.querySelector('span').textContent = '正在添加…';
  try {
    const list = await invoke('add_custom_station', { name, url });
    state.library = Array.isArray(list) ? list : [];
    state.customSaving = false;
    closeCustomModal();
    renderLibrary();
    if (!state.searching) renderResults();
    showToast(`已将“${name}”添加到媒体库`, 'success');
  } catch (error) {
    showCustomError(friendlyError(error));
    button.disabled = false;
    button.querySelector('span').textContent = '添加到媒体库';
    state.customSaving = false;
  }
}

/* ── Navigation & events ──────────────────────────────── */

function setView(view) {
  state.view = view;
  for (const item of $$('.nav-item[data-view]')) {
    const active = item.dataset.view === view;
    item.classList.toggle('active', active);
    if (active) item.setAttribute('aria-current', 'page'); else item.removeAttribute('aria-current');
  }
  $('#open-settings').classList.toggle('active', view === 'settings');
  for (const section of $$('.view')) section.classList.toggle('active', section.id === `view-${view}`);
  $('#main-scroll').scrollTop = 0;
  if (view === 'library') renderLibrary();
  if (view === 'settings') fillSettingsForm();
}

function bindEvents() {
  for (const item of $$('.nav-item[data-view]')) {
    item.addEventListener('click', () => setView(item.dataset.view));
  }
  $('#open-settings').addEventListener('click', () => setView('settings'));

  const searchInput = $('#search-input');
  searchInput.addEventListener('input', () => {
    $('#search-clear').hidden = searchInput.value.length === 0;
  });
  $('#search-clear').addEventListener('click', () => {
    const hadQuery = state.query.length > 0;
    searchInput.value = '';
    state.query = '';
    $('#search-clear').hidden = true;
    searchInput.focus();
    if (hadQuery) loadDiscovery();
  });
  $('#search-form').addEventListener('submit', (event) => {
    event.preventDefault();
    state.query = searchInput.value.trim();
    state.activeTag = '';
    updateChipUI();
    $('#search-clear').hidden = searchInput.value.length === 0;
    loadDiscovery();
  });
  for (const chip of $$('#mood-chips .chip')) {
    chip.addEventListener('click', () => {
      state.activeTag = chip.dataset.tag || '';
      state.query = '';
      searchInput.value = '';
      $('#search-clear').hidden = true;
      updateChipUI();
      loadDiscovery();
    });
  }
  $('#filter-country').addEventListener('change', (event) => {
    state.country = event.target.value;
    loadDiscovery();
  });
  $('#filter-language').addEventListener('change', (event) => {
    state.language = event.target.value;
    loadDiscovery();
  });

  $('#add-custom-btn').addEventListener('click', openCustomModal);
  $('#close-modal-btn').addEventListener('click', closeCustomModal);
  $('#cancel-modal-btn').addEventListener('click', closeCustomModal);
  $('#custom-modal').addEventListener('mousedown', (event) => {
    if (event.target === $('#custom-modal')) closeCustomModal();
  });
  $('#custom-form').addEventListener('submit', submitCustomStation);

  $('#settings-form').addEventListener('submit', saveSettings);
  $('#set-volume').addEventListener('input', updateSettingsVolumeUI);

  $('#play-btn').addEventListener('click', togglePlayback);
  $('#stop-btn').addEventListener('click', stopPlayback);
  $('#mute-btn').addEventListener('click', toggleMute);
  $('#record-btn').addEventListener('click', toggleRecording);

  const volume = $('#volume');
  volume.addEventListener('input', () => {
    const percent = Number(volume.value);
    volume.style.setProperty('--val', `${percent}%`);
    window.clearTimeout(state.volumeTimer);
    state.volumeTimer = window.setTimeout(() => commitVolume(percent / 100), 160);
  });
  volume.addEventListener('change', () => {
    window.clearTimeout(state.volumeTimer);
    commitVolume(Number(volume.value) / 100);
  });

  window.addEventListener('keydown', (event) => {
    if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return;
    if (state.customModalOpen) {
      if (event.key === 'Escape') {
        event.preventDefault();
        closeCustomModal();
      }
      return;
    }
    const target = event.target;
    if (target && typeof target.closest === 'function' && target.closest('input, textarea, select, button, [role="button"], a')) return;
    const key = event.key.toLowerCase();
    if (event.code === 'Space' || key === ' ') {
      event.preventDefault();
      togglePlayback();
    } else if (key === 'm') {
      toggleMute();
    } else if (key === 'r') {
      toggleRecording();
    }
  });
}

async function pollStatus() {
  try {
    const status = await invoke('get_playback_status');
    applyStatus(status);
  } catch {
    // Transient failures while the window is closing are not actionable.
  }
}

async function init() {
  if (!invoke) {
    document.body.innerHTML = '<div style="padding:40px;color:#fff;font:16px Segoe UI,sans-serif;">Shortwave 需要运行在桌面应用中。</div>';
    return;
  }
  bindEvents();
  $('#test-notification').addEventListener('click', async () => {
    try { await invoke('test_notification'); showToast('已发送测试通知；如未显示，请检查 Windows 通知设置或勿扰模式。', 'info', 5000); }
    catch (error) { showToast(friendlyError(error), 'error', 5000); }
  });
  renderLibrary();
  let recordLabelTimer = null;
  if (tauri?.event?.listen) {
    await tauri.event.listen('playback-changed', (event) => {
      applyStatus(event.payload);
      if (state.status.recording_path && recordLabelTimer === null) {
        recordLabelTimer = window.setInterval(updateRecordLabel, 1000);
      } else if (!state.status.recording_path && recordLabelTimer !== null) {
        window.clearInterval(recordLabelTimer);
        recordLabelTimer = null;
        updateRecordLabel();
      }
    }).catch((error) => {
      console.warn('Playback event subscription failed', error);
      // Compatibility fallback only; a normal desktop build receives events.
      window.setInterval(pollStatus, 2000);
    });
  }
  const discovery = loadDiscovery();
  await pollStatus();
  try {
    state.settings = await invoke('get_settings');
    if (state.view === 'settings') fillSettingsForm();
  } catch (error) {
    showToast(`读取设置失败：${friendlyError(error)}`, 'error', 4500);
  }
  await refreshLibrary();
  await discovery;
}

init();
