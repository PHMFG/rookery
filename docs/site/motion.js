const CELL = 4;
const BEAT = 1000 / 30;
const BAYER = [
  [0, 32, 8, 40, 2, 34, 10, 42],
  [48, 16, 56, 24, 50, 18, 58, 26],
  [12, 44, 4, 36, 14, 46, 6, 38],
  [60, 28, 52, 20, 62, 30, 54, 22],
  [3, 35, 11, 43, 1, 33, 9, 41],
  [51, 19, 59, 27, 49, 17, 57, 25],
  [15, 47, 7, 39, 13, 45, 5, 37],
  [63, 31, 55, 23, 61, 29, 53, 21],
];
const reduced_motion = matchMedia('(prefers-reduced-motion: reduce)');

const threshold = (column, row) => (BAYER[row & 7][column & 7] + 0.5) / 64;

function curve(x1, y1, x2, y2) {
  const bezier = (p, q, u) => 3 * p * u * (1 - u) ** 2 + 3 * q * u * u * (1 - u) + u ** 3;
  return time => {
    if (time <= 0) return 0;
    if (time >= 1) return 1;
    let [low, high] = [0, 1];
    for (let turn = 0; turn < 24; turn++) {
      const middle = (low + high) / 2;
      if (bezier(x1, x2, middle) < time) low = middle;
      else high = middle;
    }
    return bezier(y1, y2, low);
  };
}

const S_CURVE = curve(0.5, 0, 0.35, 1);
const BRAKE = curve(0.2, 0.7, 0.3, 1);

const DISTANCES = {
  left: column => column,
  right: (column, row, grid) => grid.columns - 1 - column,
  top: (column, row) => row,
  bottom: (column, row, grid) => grid.rows - 1 - row,
  corner: (column, row) => column + row,
};

function front(origin, width, progress, grid) {
  const distance = DISTANCES[origin];
  const farthest = Math.max(
    distance(0, 0, grid),
    distance(grid.columns - 1, 0, grid),
    distance(0, grid.rows - 1, grid),
    distance(grid.columns - 1, grid.rows - 1, grid),
  );
  const limit = progress * (farthest + width);
  return (column, row) => distance(column, row, grid) + width * threshold(column, row) < limit;
}

function ring(point, width, progress, grid) {
  const distance = (column, row) => Math.hypot(column + 0.5 - point.column, row + 0.5 - point.row);
  const farthest = Math.max(
    distance(0, 0),
    distance(grid.columns - 1, 0),
    distance(0, grid.rows - 1),
    distance(grid.columns - 1, grid.rows - 1),
  );
  const reach = progress * (farthest + width);
  return (column, row) => {
    const inside = (reach - distance(column, row)) / width;
    return threshold(column, row) < 1.6 * (1 - Math.abs(2 * inside - 1));
  };
}

function march(beats, draw, finish) {
  const started = performance.now();
  let drawn = 0;
  let request = 0;
  const step = now => {
    const beat = Math.min(beats, Math.floor((now - started) / BEAT) + 1);
    if (beat > drawn) {
      drawn = beat;
      draw(beat / beats);
    }
    if (drawn < beats) request = requestAnimationFrame(step);
    else finish?.();
  };
  request = requestAnimationFrame(step);
  return () => cancelAnimationFrame(request);
}

class Cells {
  constructor(owner) {
    this.owner = owner;
    this.host = document.createElement('span');
    this.host.className = 'cells';
    this.host.setAttribute('aria-hidden', 'true');
    this.canvas = document.createElement('canvas');
    this.host.append(this.canvas);
    owner.prepend(this.host);
    this.measure();
  }

  measure() {
    const { clientWidth: width, clientHeight: height } = this.host;
    this.resize(Math.ceil(width / CELL), Math.ceil(height / CELL));
    this.canvas.style.width = `${this.grid.columns * CELL}px`;
    this.canvas.style.height = `${this.grid.rows * CELL}px`;
  }

  resize(columns, rows) {
    this.grid = { columns, rows };
    this.canvas.width = columns;
    this.canvas.height = rows;
    this.brush = this.canvas.getContext('2d');
  }

  paint(color, lit) {
    const { columns, rows } = this.grid;
    this.brush.clearRect(0, 0, columns, rows);
    this.brush.fillStyle = color;
    for (let row = 0; row < rows; row++)
      for (let column = 0; column < columns; column++)
        if (lit(column, row)) this.brush.fillRect(column, row, 1, 1);
  }

  remove() {
    this.host.remove();
  }
}

const color = (owner, name) => getComputedStyle(owner).getPropertyValue(name).trim();

function nearest_side(owner, event) {
  const area = owner.getBoundingClientRect();
  const distances = {
    left: event.clientX - area.left,
    right: area.right - event.clientX,
    top: event.clientY - area.top,
    bottom: area.bottom - event.clientY,
  };
  return Object.keys(distances).reduce((one, other) => (distances[other] < distances[one] ? other : one));
}

const sweeps = new WeakMap();

function sweep(owner, inside, event) {
  const running = sweeps.get(owner);
  if (running) {
    running.direction *= -1;
    return;
  }
  const side = nearest_side(owner, event);
  const cells = new Cells(owner);
  const fresh = { direction: 1, time: 0, cells };
  sweeps.set(owner, fresh);
  owner.classList.remove('swept');
  let last = performance.now() - BEAT;
  const step = now => {
    if (now - last >= BEAT) {
      last = now;
      fresh.time += fresh.direction / 10;
      const passed = front(side, 8, BRAKE(fresh.time), cells.grid);
      cells.paint(color(owner, '--sweep'), (column, row) => passed(column, row) === inside);
    }
    const finished = fresh.direction > 0 ? fresh.time > 0.999 : fresh.time < 0.001;
    if (!finished) return requestAnimationFrame(step);
    sweeps.delete(owner);
    owner.classList.toggle('swept', (fresh.time > 0.5) === inside);
    cells.remove();
  };
  requestAnimationFrame(step);
}

function peck(owner, event) {
  const area = owner.getBoundingClientRect();
  const point = {
    column: (event.clientX - area.left) / CELL,
    row: (event.clientY - area.top) / CELL,
  };
  const cells = new Cells(owner);
  march(
    14,
    time => cells.paint(color(owner, '--peck') || color(owner, '--border-strong'), ring(point, 4, BRAKE(time), cells.grid)),
    () => cells.remove(),
  );
}

function span(time, start, end) {
  return Math.min(1, Math.max(0, (time - start) / (end - start)));
}

function echo(owner) {
  const reach = 6;
  const canvas = document.createElement('canvas');
  const columns = Math.ceil(owner.offsetWidth / CELL) + 2 * reach;
  const rows = Math.ceil(owner.offsetHeight / CELL) + 2 * reach;
  canvas.className = 'echo';
  canvas.width = columns;
  canvas.height = rows;
  canvas.style.cssText = `width:${columns * CELL}px;height:${rows * CELL}px;left:${-reach * CELL}px;top:${-reach * CELL}px`;
  owner.append(canvas);
  const brush = canvas.getContext('2d');
  march(
    25,
    time => {
      brush.clearRect(0, 0, columns, rows);
      brush.fillStyle = color(document.documentElement, '--strong');
      for (const delay of [0, 0.2]) {
        const part = span(time, delay, 0.8 + delay);
        const at = Math.ceil(BRAKE(part) * reach);
        const lost = span(part, 0.35, 1);
        for (let row = 0; row < rows; row++)
          for (let column = 0; column < columns; column++) {
            const from_edge = Math.min(column, columns - 1 - column, row, rows - 1 - row);
            if (part > 0 && reach - from_edge === at && threshold(column, row) >= lost)
              brush.fillRect(column, row, 1, 1);
          }
      }
    },
    () => canvas.remove(),
  );
}

function masks({ height, rising, width, beats, ease }) {
  const rows = Math.ceil(height / CELL);
  const point = CELL * devicePixelRatio;
  const band = width + 2;
  const canvas = document.createElement('canvas');
  canvas.width = 8 * point;
  canvas.height = band * point;
  const brush = canvas.getContext('2d');
  return Array.from({ length: beats + 1 }, (_, beat) => {
    const limit = ease(beat / beats) * (rows + width);
    const full_rows = Math.max(0, Math.floor(limit - width));
    const top_edge = rising ? rows - full_rows - band : full_rows;
    brush.clearRect(0, 0, canvas.width, canvas.height);
    for (let row = 0; row < band; row++)
      for (let column = 0; column < 8; column++) {
        const distance = rising ? rows - 1 - top_edge - row : top_edge + row;
        if (distance + width * threshold(column, top_edge + row) < limit)
          brush.fillRect(column * point, row * point, point, point);
      }
    return {
      maskImage: `url(${canvas.toDataURL()}),linear-gradient(#000,#000)`,
      maskPosition: `0 ${top_edge * CELL}px,0 ${rising ? (top_edge + band) * CELL : 0}px`,
      maskSize: `${8 * CELL}px ${band * CELL}px,100% ${full_rows * CELL}px`,
      maskRepeat: 'repeat-x,no-repeat',
      offset: beat / beats,
      easing: 'steps(1,end)',
    };
  });
}

function unfold(sheet, content) {
  if (reduced_motion.matches) return;
  sheet.animate(
    masks({ height: sheet.offsetHeight, rising: false, width: 8, beats: 14, ease: BRAKE }),
    { duration: 14 * BEAT },
  );
  content.slice(0, 8).forEach((row, position) =>
    row.animate(
      [
        { opacity: 0, transform: 'translateY(4px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 200, delay: 67 * (position + 1), fill: 'backwards', easing: 'cubic-bezier(.2,.7,.3,1)' },
    ),
  );
}

async function nightfall(swap, darkens) {
  if (!document.startViewTransition || reduced_motion.matches) return swap();
  const transition = document.startViewTransition(swap);
  const began = await transition.ready.then(() => true, () => false);
  if (!began) return;
  document.documentElement.animate(
    masks({ height: innerHeight, rising: darkens, width: 16, beats: 36, ease: S_CURVE }),
    { duration: 36 * BEAT, fill: 'both', pseudoElement: '::view-transition-new(root)' },
  );
}

function arrive(photo, image) {
  if (reduced_motion.matches) return;
  const cells = new Cells(photo);
  const tone = color(photo, '--control');
  cells.paint(tone, () => true);
  const open = () => {
    cells.measure();
    cells.paint(tone, () => true);
    march(
      25,
      time => {
        const passed = front('corner', 8, BRAKE(time), cells.grid);
        cells.paint(tone, (column, row) => !passed(column, row));
      },
      () => cells.remove(),
    );
  };
  image.addEventListener('load', open, { once: true });
  image.addEventListener('error', () => cells.remove(), { once: true });
}

function reveal_brand(cover) {
  if (reduced_motion.matches) return;
  const cells = new Cells(cover);
  cells.resize(98, 119);
  cells.canvas.style.cssText = '';
  cells.paint('#131313', () => true);
  march(
    64,
    time => {
      const passed = front('top', 8, S_CURVE(time), cells.grid);
      cells.paint('#131313', (column, row) => !passed(column, row));
    },
    () => cells.remove(),
  );
}
