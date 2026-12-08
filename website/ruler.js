// Ruler on the right edge.
// Rest and scroll: the ruler has the scale of the page and slides with it.
// Hover: the ruler eases to the scale of the screen, so all 101 ticks show.
// Sections with data-ruler="Name" get a large name on the strip.
// It is decoration: hidden from screen readers and without a focus stop.
(() => {
  const ruler = document.querySelector(".ruler");
  const namesBox = document.querySelector(".names");
  if (!ruler || !namesBox) return;

  // 101 ticks, one for each 1% of the page. A number shows every 5%.
  const track = ruler.querySelector(".track");
  for (let i = 0; i <= 100; i++) {
    const t = document.createElement("span");
    t.className = "tick" + (i % 5 === 0 ? " five" : "") + (i % 10 === 0 ? " ten" : "");
    t.style.setProperty("--i", String(i));
    t.innerHTML = "<i></i>" + (i % 5 === 0 ? "<b>" + i + "</b>" : "");
    track.appendChild(t);
  }

  const ticks = [...ruler.querySelectorAll(".tick")];
  const box = ruler.querySelector(".box");
  const boxText = box.querySelector("b");
  const hover = ruler.querySelector(".hover");
  const hoverText = hover.querySelector("b");
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const PAD = 16;
  const BAND = 56;

  // One link for each section that has a ruler name. Each name is split into letters.
  const sections = [...document.querySelectorAll("[data-ruler]")].map(el => {
    const a = document.createElement("a");
    a.href = el.id ? "#" + el.id : "#";
    a.draggable = false;
    a.tabIndex = -1;
    namesBox.appendChild(a);
    return { el, a, y: 0, letters: [], n: 0 };
  });
  // Measure each letter at full size. dist = space from the letter's right edge to the word's right edge.
  const buildNames = () => {
    sections.forEach(q => {
      q.a.textContent = "";
      q.letters = [];
      const text = (q.el.dataset.ruler || "").toUpperCase();
      const probe = document.createElement("span");
      probe.className = "l";
      probe.style.cssText = "position:absolute;visibility:hidden;right:auto;left:0;opacity:1";
      probe.textContent = text;
      namesBox.appendChild(probe);
      const node = probe.firstChild;
      const full = probe.getBoundingClientRect();
      for (let m = 0; m < text.length; m++) {
        const r = document.createRange();
        r.setStart(node, m);
        r.setEnd(node, m + 1);
        const b = r.getBoundingClientRect();
        if (text[m] === " ") continue;
        const s = document.createElement("span");
        s.className = "l";
        s.textContent = text[m];
        q.a.appendChild(s);
        q.letters.push({ s, dist: full.right - b.right });
      }
      q.n = q.letters.length;
      probe.remove();
    });
  };
  buildNames();
  if (document.fonts) document.fonts.ready.then(() => { buildNames(); queue(); });

  let docH = 1;
  let mode = 0; // 0 = scale of the page, 1 = scale of the screen
  let target = 0;
  let pointerY = 0;
  let queued = false;
  let hoverIn = false;
  let scrollTimer = 0;
  let leaveTimer = 0;
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const fmt = p => String(Math.round(clamp(p, 0, 100))).padStart(3, "0") + "%";

  const draw = () => {
    queued = false;
    const vh = innerHeight;
    const sy = scrollY;
    mode = calm ? target : lerp(mode, target, 0.16);
    if (Math.abs(mode - target) < 0.003) mode = target;

    ticks.forEach((t, i) => {
      const pageY = (i / 100) * docH - sy;
      const screenY = PAD + (i / 100) * (vh - PAD * 2);
      t.style.transform = `translate3d(0, ${lerp(pageY, screenY, mode).toFixed(1)}px, 0)`;
    });

    // The box: a reading band at the page scale, the visible window at the screen scale.
    const winTop = PAD + (sy / docH) * (vh - PAD * 2);
    const winH = Math.max((vh / docH) * (vh - PAD * 2), 14);
    const top = lerp(vh / 2 - BAND / 2, winTop, mode);
    const height = lerp(BAND, winH, mode);
    box.style.transform = `translate3d(0, ${top.toFixed(1)}px, 0)`;
    box.style.height = height.toFixed(1) + "px";
    boxText.textContent = fmt(((sy + vh / 2) / docH) * 100);

    // Section names. Each name has three places: a stack at the top (past), the current place,
    // and a stack at the bottom (upcoming). The scroll moves a name from one place to the next.
    const SMALL = 16 / 34;
    const START = vh * 0.46;
    const END = 70;
    const ease = t => 1 - Math.pow(1 - t, 3);
    const arrive = sections.map(q => clamp((START - (q.y - sy)) / (START - END), 0, 1));
    const leaveOf = i => (i + 1 < sections.length ? arrive[i + 1] : 0);
    let past = 0;
    let upcoming = 0;
    sections.forEach((_, i) => {
      past += leaveOf(i);
      upcoming += 1 - arrive[i];
    });
    const stackTop = Math.min(past, 3);
    const stackBottom = Math.min(upcoming, 3);
    // Map places for hover mode.
    const ys = sections.map(q => {
      const screenY = PAD + (q.y / docH) * (vh - PAD * 2);
      return clamp(screenY, 12, vh - 40);
    });
    const GAP = 34;
    for (let i = 1; i < ys.length; i++) ys[i] = Math.max(ys[i], ys[i - 1] + GAP);
    if (ys.length) ys[ys.length - 1] = Math.min(ys[ys.length - 1], vh - 40);
    for (let i = ys.length - 2; i >= 0; i--) ys[i] = Math.min(ys[i], ys[i + 1] - GAP);

    let beforeUp = 0;
    sections.forEach((q, i) => {
      const g = arrive[i];
      const l = leaveOf(i);
      let newer = 0; // past names newer than this one
      for (let j = i + 1; j < sections.length; j++) newer += leaveOf(j);
      const upSlot = vh - 53 - 20 * (stackBottom - 1 - beforeUp);
      const pastSlot = 59 + 20 * (stackTop - 1 - newer);
      const curSlot = 85 + 20 * stackTop;
      const upVis = clamp(3 - beforeUp, 0, 1);
      const pastVis = clamp(3 - newer, 0, 1);
      beforeUp += 1 - g;
      const n = q.n || 1;
      q.a.classList.toggle("on", mode > 0.6 || (g > 0.5 && l < 0.5));
      q.letters.forEach((L, m) => {
        const K = calm ? 0 : 0.6;
        const delay = n > 1 ? ((n - 1 - m) / (n - 1)) * K : 0;
        const gq = calm ? (g > 0.5 ? 1 : 0) : clamp(g * (1 + K) - delay, 0, 1);
        const lq = calm ? (l > 0.5 ? 1 : 0) : clamp(l * (1 + K) - (n > 1 ? (m / (n - 1)) * K : 0), 0, 1);
        const ge = ease(gq);
        const le = ease(lq);
        let scale = lerp(SMALL, 1, ge);
        scale = lerp(scale, SMALL, le);
        let y = lerp(upSlot, curSlot, ge);
        y = lerp(y, pastSlot, le);
        let black = ge * (1 - le);
        // Visibility: the stacks show 3 names. A name grows in from nothing.
        let vis = lerp(upVis, 1, ge);
        vis = lerp(vis, pastVis, le);
        // Hover mode: full size, black, at the map place.
        scale = lerp(scale, 1, mode);
        y = lerp(y, ys[i], mode);
        black = lerp(black, 1, mode);
        vis = lerp(vis, 1, mode);
        const x = -L.dist * scale;
        L.s.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) scale(${scale.toFixed(3)})`;
        L.s.style.opacity = vis.toFixed(2);
        L.s.style.color = `color-mix(in srgb, var(--ink-strong) ${Math.round(black * 100)}%, var(--name-gray))`;
      });
    });

    if (mode !== target) queue();
  };
  const queue = () => {
    if (!queued) {
      queued = true;
      requestAnimationFrame(draw);
    }
  };
  const measure = () => {
    docH = Math.max(document.documentElement.scrollHeight, 1);
    sections.forEach(s => { s.y = s.el.getBoundingClientRect().top + scrollY; });
    queue();
  };
  const scrolling = () => scrollTimer !== 0;
  const setHover = on => {
    hoverIn = on;
    target = on ? 1 : 0;
    ruler.classList.toggle("over", on);
    ruler.classList.toggle("live", on || scrolling());
    namesBox.classList.toggle("show", on);
    queue();
  };

  addEventListener("scroll", () => {
    ruler.classList.add("live");
    clearTimeout(scrollTimer);
    scrollTimer = setTimeout(() => {
      scrollTimer = 0;
      if (!hoverIn) ruler.classList.remove("live");
    }, 900);
    queue();
  }, { passive: true });
  addEventListener("resize", measure);
  new ResizeObserver(measure).observe(document.body);
  measure();

  const percentAt = y => {
    const vh = innerHeight;
    return target === 1 ? ((y - PAD) / (vh - PAD * 2)) * 100 : ((scrollY + y) / docH) * 100;
  };
  const enter = () => { clearTimeout(leaveTimer); setHover(true); };
  const leave = () => { clearTimeout(leaveTimer); leaveTimer = setTimeout(() => setHover(false), 180); };
  ruler.addEventListener("pointerenter", enter);
  ruler.addEventListener("pointerleave", leave);
  namesBox.addEventListener("pointerenter", enter);
  namesBox.addEventListener("pointerleave", leave);
  ruler.addEventListener("pointermove", e => {
    pointerY = e.clientY;
    hover.style.transform = `translate3d(0, ${pointerY}px, 0)`;
    hoverText.textContent = fmt(percentAt(pointerY));
  });
  // Press and drag on the strip to move the page. A single press jumps to that place.
  let dragging = false;
  const scrollToY = y => {
    const p = clamp(percentAt(y), 0, 100) / 100;
    scrollTo({ top: p * docH - innerHeight / 2, behavior: "auto" });
  };
  ruler.addEventListener("pointerdown", e => {
    e.preventDefault();
    getSelection()?.removeAllRanges();
    dragging = true;
    ruler.setPointerCapture(e.pointerId);
    ruler.classList.add("drag");
    scrollToY(e.clientY);
  });
  ruler.addEventListener("pointermove", e => { if (dragging) scrollToY(e.clientY); });
  const stop = e => {
    if (!dragging) return;
    dragging = false;
    ruler.classList.remove("drag");
    if (ruler.hasPointerCapture(e.pointerId)) ruler.releasePointerCapture(e.pointerId);
    if (e.clientX < innerWidth - 60) leave();
  };
  ruler.addEventListener("pointerup", stop);
  ruler.addEventListener("pointercancel", stop);
  ruler.addEventListener("selectstart", e => e.preventDefault());
})();
