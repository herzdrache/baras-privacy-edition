const scene = document.getElementById('scene');
const token = location.hash.slice(1);
const overlays = new Map();
const headers = { Authorization: 'Bearer ' + token };

function removeFrame(id) {
  const frame = overlays.get(id);
  if (!frame) return;
  frame.image.remove();
  URL.revokeObjectURL(frame.url);
  overlays.delete(id);
}

function clearScene() {
  for (const id of overlays.keys()) removeFrame(id);
}

let privacyRevision;
async function refresh() {
  try {
    const response = await fetch('/scene', { headers, cache: 'no-store' });
    if (!response.ok) throw new Error('Scene unavailable');
    const state = await response.json();
    if (privacyRevision !== state.privacy_revision) {
      clearScene();
      privacyRevision = state.privacy_revision;
    }
    const active = new Set(state.frames.map(frame => frame.id));
    for (const id of overlays.keys()) {
      if (!active.has(id)) removeFrame(id);
    }

    const results = await Promise.allSettled(state.frames.map(async frame => {
      const existing = overlays.get(frame.id);
      if (existing?.revision === frame.revision) return;
      const url = '/frame/' + encodeURIComponent(frame.id) + '.png?p=' + state.privacy_revision;
      const response = await fetch(url, { headers, cache: 'no-store' });
      if (!response.ok) {
        removeFrame(frame.id);
        return;
      }
      const image = existing?.image ?? document.createElement('img');
      const objectUrl = URL.createObjectURL(await response.blob());
      image.className = 'overlay';
      image.alt = '';
      image.style.left = frame.x + 'px';
      image.style.top = frame.y + 'px';
      image.style.width = frame.width + 'px';
      image.style.height = frame.height + 'px';
      image.src = objectUrl;
      if (!existing) scene.appendChild(image);
      if (existing) URL.revokeObjectURL(existing.url);
      overlays.set(frame.id, { image, url: objectUrl, revision: frame.revision });
    }));
    if (results.some(result => result.status === 'rejected')) clearScene();
  } catch (_) {
    clearScene();
  }
}

async function poll() {
  await refresh();
  window.setTimeout(poll, 100);
}

if (/^[0-9a-f]{64}$/.test(token)) poll();
