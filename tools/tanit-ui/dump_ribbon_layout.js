const fs = require('fs');
const path = require('path');

const htmlPath = path.join(__dirname, '../../docs/design/tanit-ui/tanit_workspace.html');
const htmlContent = fs.readFileSync(htmlPath, 'utf8');

// Extract RIBBON_SRC from tanit_workspace.html
const srcMatch = htmlContent.match(/const RIBBON_SRC = `([\s\S]*?)`;/);
if (!srcMatch) {
  console.error("Could not find RIBBON_SRC in tanit_workspace.html");
  process.exit(1);
}
const RIBBON_SRC = srcMatch[1];

const RIBBON_CONFIG = (() => {
  const R = {}; let tab, g, sub;
  RIBBON_SRC.trim().split('\n').forEach(l => {
    l = l.trim(); if (!l) return;
    if (l[0] === '@') { tab = R[l.slice(1)] = []; }
    else if (l[0] === '#') { g = { name: l.slice(1), items: [] }; tab.push(g); sub = null; }
    else if (l[0] === '>') { sub = l.slice(1); }
    else if (l[0] === '^') {
      const [n, ic, , k] = l.slice(1).split('|');
      const last = g.items[g.items.length - 1];
      (last.vars = last.vars || []).push({ n, ic, m: 'D', k, lb: n, sub: null, on: true });
    }
    else if (l[0] === '~') {
      g.layout = l.slice(1).split(';').map(p => { const [t, names] = p.split(':'); return { t, n: names.split(',') }; });
    }
    else {
      const t = l[0] === '+'; if (t) l = l.slice(1);
      const [n, ic, m, k, lb] = l.split('|');
      g.items.push({ n, ic, m: m || 'R', k, lb: lb || n, sub, t, on: true });
    }
  });
  return R;
})();

const PZ_SPAN = { 3: 2, 2: 3, 1: 6 };
const pzChunk = (a, n) => { const o = []; for (let i = 0; i < a.length; i += n) o.push(a.slice(i, i + n)); return o; };

const PZ_CUSTOM = {
  'Sketch/Constrain': {
    xl: ['Coincident', 'Sketch Dimension', 'Equal'], key: 'Sketch Dimension',
    L: ['Horizontal/Vertical', 'Parallel', 'Perpendicular', 'Tangent', 'Concentric'],
    R: ['Collinear', 'Symmetry', 'MidPoint', 'Fix/Unfix', 'Normal/Construction']
  },
  'Model/Sketch': {
    cols: [
      { kind: 'xl', tiles: ['Create Sketch'], key: true },
      { kind: 's', tiles: ['3D Sketch', 'Edit Sketch', 'Project'] },
      { kind: 'xl', tiles: ['3D Brush'] }
    ]
  },
  'Model/Create': {
    cols: [
      { kind: 'xl', tiles: ['Sweep'] },
      { kind: 'xl', tiles: ['Extrude'] },
      { kind: 'xl', tiles: ['Revolve'] },
      { kind: 's', tiles: ['Loft', 'Coil'] },
      { kind: 'xl', tiles: ['Hole'] },
      { kind: 's', tiles: ['Box', 'Cylinder', 'Sphere'] }
    ]
  },
  'Model/Modify': {
    cols: [
      { kind: 'xl', tiles: ['Fillet'] },
      { kind: 'xl', tiles: ['Chamfer'] },
      { kind: 'xl', tiles: ['Press Pull'] },
      { kind: 'xl', tiles: ['Shell'] },
      { kind: 's', tiles: ['Draft', 'Scale', 'Combine'] }
    ]
  },
  'Model/Arrange': {
    cols: [
      { kind: 'xl', tiles: ['Move / Copy'] },
      { kind: 'xl', tiles: ['Mirror'] },
      { kind: 'xl', tiles: ['Rectangular Pattern'] },
      { kind: 's', tiles: ['Circular Pattern', 'Pattern on Path', 'Align'] }
    ]
  },
  'Model/Configure': {
    cols: [
      { kind: 'xl', tiles: ['Change Parameters'] },
      { kind: 'xl', tiles: ['Display Configuration Table'] }
    ]
  },
  'Model/Construct': {
    cols: [
      { kind: 's', tiles: ['Offset Plane', 'Midplane', 'Plane Through Two Edges'] },
      { kind: 'xl', tiles: ['Plane'] },
      { kind: 'xl', tiles: ['Axis'] },
      { kind: 'xl', tiles: ['Point'] },
      { kind: 's', tiles: ['Axis Through Cylinder/Cone/Torus', 'Point At Center Of Circle/Sphere/Torus', 'Point At Vertex'] }
    ]
  }
};

const PZ_LIKELY = new Set(['Sweep', 'Loft', 'Box', 'Cylinder', 'Sphere', 'Rib', 'Thread', 'Coil', 'Combine', 'Split Body', 'Draft', 'Offset Plane', 'Offset Face']);

function planTab(tabName) {
  const config = RIBBON_CONFIG[tabName];
  if (!config) return null;
  let pzGroupNo = 0;

  return config.map(group => {
    const by = n => group.items.find(i => i.n === n);
    const shown = new Set();
    let cols;
    const cu = PZ_CUSTOM[tabName + '/' + group.name];

    if (cu) {
      if (cu.cols) {
        cols = cu.cols.map(c => ({
          kind: c.kind,
          key: !!c.key,
          tiles: c.tiles.map(n => by(n) || { n, lb: n, m: 'R', k: null }).filter(Boolean)
        }));
        cu.cols.forEach(c => c.tiles.forEach(n => shown.add(n)));
      } else {
        const side = names => pzChunk(names.map(by).filter(Boolean), 3).map(t => ({ kind: 's', tiles: t }));
        cols = [
          ...side(cu.L),
          ...cu.xl.map(n => ({ kind: 'xl', tiles: [by(n)], key: n === cu.key })),
          ...side(cu.R).reverse()
        ];
        [...cu.xl, ...cu.L, ...cu.R].forEach(n => shown.add(n));
      }
    } else {
      const mains = group.items.filter(i => i.m !== 'D' && i.m !== 'S' && !i.t);
      const lay = group.layout && new Set(group.layout.flatMap(b => b.n));
      let xl, pool;
      if (lay) {
        const L = new Set(group.layout.filter(b => b.t === 'L').flatMap(b => b.n));
        xl = group.items.filter(i => L.has(i.n));
        pool = group.items.filter(i => lay.has(i.n) && !L.has(i.n));
      } else {
        const pick = mains.length <= 4 || mains.every(i => i.vars) ? mains : [...mains.filter(i => i.k), ...mains.filter(i => !i.k)].slice(0, 3);
        xl = mains.filter(i => pick.includes(i));
        pool = mains.filter(i => !pick.includes(i));
      }
      const rest = group.items.filter(i => i.m === 'D' && !i.t && !xl.includes(i) && !pool.includes(i));
      const cand = [...pool, ...rest.filter(i => PZ_LIKELY.has(i.n)), ...rest.filter(i => !PZ_LIKELY.has(i.n))];
      const k = cand.length;
      const h = xl.length;
      let Lc = [], Rc = [], Mc = [];

      if (h === 2) {
        Mc = k >= 2 ? cand.slice(0, Math.min(k, 3)) : [];
      } else if (h === 1 || h === 3) {
        if (k >= 4) {
          Lc = cand.slice(0, 2);
          Rc = cand.slice(2, 4);
        } else if (k >= 2) {
          Rc = cand.slice(0, k);
        }
      } else if (h === 0) {
        Rc = cand.slice(0, 3);
      }

      [...xl, ...Lc, ...Rc, ...Mc].forEach(i => shown.add(i.n));
      const X = i => ({ kind: 'xl', tiles: [i] });
      const C = a => a.length ? [{ kind: 's', tiles: a }] : [];
      cols = h === 2 && Mc.length ? [X(xl[0]), ...C(Mc), X(xl[1])] : [...C(Lc), ...xl.map(X), ...C(Rc)];
      if (h === 1 && !Lc.length && Rc.length && (pzGroupNo++ % 2 !== 0)) {
        cols.reverse();
      }
    }

    const sel = group.items.find(i => i.m === 'S');
    const finalCols = cols.map(c => {
      const span = c.kind === 'xl' ? 6 : PZ_SPAN[c.tiles.length];
      return {
        kind: c.kind,
        key: !!c.key,
        span,
        tiles: c.tiles.map(t => ({
          name: t.n,
          label: t.lb,
          mode: t.m,
          shortcut: t.k || null,
          vars: t.vars ? t.vars.map(v => v.n) : undefined
        }))
      };
    });

    if (sel) {
      finalCols.push({
        kind: 'S',
        key: false,
        span: 6,
        tiles: [{
          name: sel.n,
          label: sel.lb,
          mode: 'S',
          shortcut: null
        }]
      });
    }

    const hidden = group.items.filter(it => it.m !== 'O' && it.m !== 'S' && !shown.has(it.n)).map(it => it.n);

    return {
      group: group.name,
      columns: finalCols,
      hidden
    };
  });
}

const result = {};
for (const tabName of Object.keys(RIBBON_CONFIG)) {
  result[tabName] = planTab(tabName);
}

const outputPath = path.join(__dirname, '../../docs/design/tanit-ui/ribbon_layout_golden.json');
fs.writeFileSync(outputPath, JSON.stringify(result, null, 2), 'utf8');
console.log("Successfully generated ribbon layout golden file at:", outputPath);
