import { DUR, buildEvents } from './timeline.js';
import { renderFilm, setAssets, getTexts } from './film.js';

const canvas = document.getElementById('c');
const g = canvas.getContext('2d');

window.DUR = DUR;
window.EV = buildEvents();
window.TEXTS = (t) => getTexts(t);
window.render = (t) => renderFilm(g, t);

const ASSET_KEYS = [
  'dormant_idle',
  'dormant_media',
  'dormant_otp',
  'dormant_hud',
  'dormant_shot',
  'dormant_shot_open',
  'peek_media',
  'home_dark',
  'home_emerald',
  'home_light',
  'quick_dark',
  'quick_dark_drag',
  'quick_light',
  'clips_dark',
  'clips_dark_2',
  'drop_dark',
  'limits_dark',
  'health_dark',
  'work_dark',
  'search_dark',
  'settings_dark',
];

function loadImage(src) {
  return new Promise((res) => {
    const img = new Image();
    img.onload = () => res(img);
    img.onerror = () => res(null);
    img.src = src;
  });
}

async function boot() {
  try {
    await Promise.all([
      document.fonts.load('400 24px Inter'),
      document.fonts.load('500 24px Inter'),
      document.fonts.load('600 40px Inter'),
      document.fonts.load('600 140px InterTight'),
      document.fonts.load('500 18px JBMono'),
      document.fonts.ready,
    ]);
  } catch (_) {}

  const entries = await Promise.all([
    loadImage('./kuro-icon.png').then((img) => ['icon', img]),
    ...ASSET_KEYS.map((k) => loadImage(`./assets/${k}.png`).then((img) => [k, img])),
  ]);

  const assets = Object.fromEntries(entries);
  setAssets(assets);

  renderFilm(g, 0);
  window.READY = true;
}

boot();
