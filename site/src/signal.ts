const alphabet = '::{}<>()?/&*+!;#%=>[]01rutsfnlet';
const palette = ['#5d1a21', '#942324', '#c32e21', '#ef3923', '#ff502b', '#ff7544', '#ffa062', '#ffe9c8'];
const tileW = 20, tileH = 28;

// Cache both polarities of each glyph. The live pass only blits tiles.
function rasterize() {
  const atlas = document.createElement('canvas');
  atlas.width = tileW * alphabet.length;
  atlas.height = tileH * palette.length * 2;
  const pen = atlas.getContext('2d')!;
  pen.font = 'bold 27px monospace';
  pen.textAlign = 'center';
  for (const [i, color] of palette.entries()) {
    for (const [j, letter] of [...alphabet].entries()) {
      const x = j * tileW, y = i * tileH * 2;
      pen.fillStyle = color;
      pen.fillText(letter, x + 10, y + 22);
      pen.fillRect(x, y + tileH, tileW, tileH);
      pen.fillStyle = '#170e14';
      pen.fillText(letter, x + 10, y + tileH + 22);
    }
  }
  return atlas;
}

function sample(node: HTMLElement, cols: number, rows: number) {
  const test = document.createElement('canvas').getContext('2d')!;
  const [head, eyes] = Array.from(node.querySelectorAll('path'), p => new Path2D(p.getAttribute('d')!));
  test.canvas.width = cols;
  test.canvas.height = rows;
  test.font = `900 ${Math.floor(cols * .34)}px Geist, sans-serif`;
  test.textAlign = 'center';
  test.fillText('Pong!', cols / 2, rows * .64, cols * .83);
  const answer = test.getImageData(0, 0, cols, rows).data;
  const cells = [];
  let seed = 314;
  const random = () => ((seed = Math.imul(seed, 1664525) + 1013904223 >>> 0) / 4294967296);
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < cols; x++) {
      const u = (x + .5 - cols / 2) * 704 / cols;
      const v = (y + .5 - rows / 2) * 586 / rows - 8;
      const eye = test.isPointInPath(eyes, u, v);
      const bull = eye || test.isPointInPath(head, u, v);
      const pong = answer[(y * cols + x) * 4 + 3] > 100;
      if (!bull && !pong) continue;
      const horn = Math.abs(u) / 314;
      const ridge = Math.sin(v * .023 + horn * horn * 5 + 2.2);
      const level = .51 + ridge * .21 + .15 * Math.cos(u * .034 + v * .003) - v * .00064;
      cells.push({ x, y, eye, bull, pong, level, shade: random(), phase: random(), index: Math.floor(random() * alphabet.length) });
    }
  }
  return cells;
}

export function startSignal(node: HTMLElement) {
  const canvas = node.querySelector('canvas')!;
  const ctx = canvas.getContext('2d')!;
  const atlas = rasterize();
  let cols = 0, rows = 0;
  let cells: ReturnType<typeof sample> = [];
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const hero = node.closest('section')!;
  const trigger = hero.querySelector<HTMLButtonElement>('.ping')!;
  const art = node.querySelector<HTMLButtonElement>('.switch')!;
  const output = trigger.querySelector<HTMLElement>('output')!;
  const start = performance.now();
  let answered = false, progress = 0, changedAt = 0, origin = 0;
  let frame = 0, idle: number, restore: number;
  let hovered = false;
  let tx = 0, ty = 0, px = 0, py = 0, visible = false;
  let bounds = canvas.getBoundingClientRect();
  function queue() {
    clearTimeout(idle);
    if (!frame && visible && !document.hidden) frame = requestAnimationFrame(paint);
  }
  function paint(now: number) {
    frame = 0;
    if (!visible || document.hidden) return;
    const still = reduce.matches;
    const intro = still ? 1 : Math.min(1, (now - start) / 950);
    const target = Number(answered);
    const travel = still ? 1 : Math.min(1, Math.max(0, (now - changedAt) / 420));
    progress = travel === 1 ? target : origin + (target - origin) * travel;
    const moving = Math.abs(tx - px) + Math.abs(ty - py) > .04;
    const active = intro < 1 || progress !== target || moving;
    px += (tx - px) * .14;
    py += (ty - py) * .14;
    const t = still ? 0 : Math.min(4.6, (now - start) * .001);
    const w = canvas.width / cols, h = canvas.height / rows;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    for (const { x, y, eye, bull, pong, level, shade, phase, index } of cells) {
      const dx = x - cols / 2, dy = y - rows / 2;
      const distance = Math.hypot(dx, dy * 1.45);
      const reveal = Math.min(1, intro * 1.84 - .38 * phase - .45 * distance / 50);
      if (reveal <= 0) continue;
      const front = progress * 1.8 - .4 - distance / cols - .34 * phase;
      const answering = front > 0;
      if (answering ? !pong : !bull) continue;
      const flash = Math.max(0, 1 - Math.abs(front) * 3);
      const focus = still || !hovered ? 0 : Math.max(0, 1 - Math.hypot(dx - px, (dy - py) * 1.45) / 14);
      const wave = Math.sin(x * .13 + y * .18 - t * 1.3) * .09;
      const light = .12 + .89 * level + wave + flash * .8 + focus * .71 - (1 - reveal) * .6;
      const color = answering ? (phase < .3 ? 6 : 7) : eye ? 7 : Math.min(6, Math.max(1, Math.floor(light * 5.1 + phase * 1.75 - .5)));
      const invert = eye || answering ? shade < .68 : shade < light * .82 - .13;
      const step = Math.floor(t * .47 + phase + focus * 3 + flash * 6 + reveal * 3);
      const glyph = (index + step) % alphabet.length;
      const spread = flash * .06 + (1 - reveal) ** 3 * .6;
      const left = x + dx * spread + (still ? 0 : px * .031 * (level + .3));
      const top = y + dy * spread + (still ? 0 : py * .042 * level + Math.sin(t * 1.2 + x * .04) * .18);
      ctx.drawImage(atlas, glyph * tileW, (color * 2 + Number(invert)) * tileH, tileW, tileH,
        Math.round(left * w), Math.round(top * h), Math.ceil(w), Math.ceil(h));
    }
    if (!still && active) queue();
    else if (!still && t < 4.6) idle = window.setTimeout(queue, 84);
  }
  function resize() {
    bounds = canvas.getBoundingClientRect();
    const count = bounds.width < 420 ? 54 : 78;
    if (cols !== count) {
      cols = count;
      rows = Math.round(cols * .55);
      cells = sample(node, cols, rows);
    }
    const ratio = Math.min(2, window.devicePixelRatio);
    canvas.width = Math.round(bounds.width * ratio);
    canvas.height = Math.round(bounds.height * ratio);
    queue();
  }
  new ResizeObserver(resize).observe(canvas);
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    queue();
  }).observe(canvas);
  document.addEventListener('visibilitychange', queue);
  reduce.addEventListener('change', queue);
  canvas.addEventListener('pointerenter', () => { bounds = canvas.getBoundingClientRect(); });
  canvas.addEventListener('pointermove', event => {
    if (reduce.matches || event.pointerType === 'touch') return;
    hovered = true;
    tx = (event.clientX - bounds.left) / bounds.width * cols - cols / 2;
    ty = (event.clientY - bounds.top) / bounds.height * rows - rows / 2;
    queue();
  });
  canvas.addEventListener('pointerleave', () => { hovered = false; tx = ty = 0; queue(); });
  function setAnswer(next: boolean) {
    clearTimeout(restore);
    answered = next;
    origin = progress;
    changedAt = performance.now();
    output.textContent = answered ? 'Pong!' : '';
    trigger.classList.toggle('answered', answered);
    trigger.title = answered ? 'Restore the Torero logo' : 'Try /ping';
    art.setAttribute('aria-pressed', String(answered));
    art.setAttribute('aria-label', answered ? 'Pong! Restore the Torero logo' : 'Try /ping on the Torero logo');
    if (answered) restore = window.setTimeout(() => setAnswer(false), 1800);
    queue();
  }
  const toggle = () => setAnswer(!answered);
  art.addEventListener('click', toggle);
  trigger.addEventListener('click', toggle);
  art.hidden = false;
  resize();
  node.querySelector<HTMLElement>('.fallback')!.hidden = true;
  trigger.hidden = false;
}
