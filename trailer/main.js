import { DUR, buildEvents } from './timeline.js';
import { renderFilm, setAssets, getTexts } from './film.js';

const canvas = document.getElementById('c');
const g = canvas.getContext('2d');

window.DUR = DUR;
window.EV = buildEvents();
window.TEXTS = (t) => getTexts(t);
window.render = (t) => renderFilm(g, t);

async function boot() {
  try {
    await Promise.all([
      document.fonts.load('500 40px Inter'),
      document.fonts.load('600 180px InterTight'),
      document.fonts.load('500 18px JBMono'),
      document.fonts.ready,
    ]);
  } catch (_) {}

  const icon = new Image();
  icon.src = './kuro-icon.png';
  await new Promise((res) => {
    icon.onload = res;
    icon.onerror = res;
  });
  setAssets({ icon });

  // Draw initial preview frame in interactive browser
  renderFilm(g, 0);
  window.READY = true;
}

boot();
