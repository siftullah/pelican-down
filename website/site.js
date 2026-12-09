// Points the download buttons at the latest release's files for this computer.
(() => {
  const ua = navigator.userAgent;
  const os = /Mac/.test(ua) ? "mac" : /Win/.test(ua) ? "windows" : /Linux|X11/.test(ua) ? "linux" : "";
  const names = { mac: "macOS", windows: "Windows", linux: "Linux" };
  const pick = {
    setup: n => /setup.*\.exe$/i.test(n),
    msi: n => /\.msi$/i.test(n),
    portable: n => /portable\.zip$/i.test(n),
    dmg: n => /\.dmg$/i.test(n),
    appimage: n => /\.AppImage$/i.test(n),
    deb: n => /\.deb$/i.test(n),
    rpm: n => /\.rpm$/i.test(n),
  };
  const best = { mac: "dmg", windows: "setup", linux: "appimage" };
  const hints = { mac: "Disk image (universal)", windows: "Setup (64-bit)", linux: "AppImage (x86_64)" };

  if (os) {
    document.getElementById("get-label").textContent = "Download for " + names[os];
    document.getElementById("get-meta").textContent = "For " + names[os] + " · " + hints[os];
    document.querySelectorAll(`.row[data-os="${os}"]`).forEach(r => r.classList.add("mine"));
  }

  fetch("https://api.github.com/repos/siftullah/pelican-down/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
    .then(r => (r.ok ? r.json() : Promise.reject(r.status)))
    .then(rel => {
      const url = kind => (rel.assets || []).find(a => pick[kind](a.name))?.browser_download_url;
      document.getElementById("version").textContent = rel.tag_name;
      document.getElementById("news").textContent = "What's new in " + rel.tag_name;
      document.querySelectorAll("[data-asset]").forEach(a => {
        const u = url(a.dataset.asset);
        if (u) a.href = u;
      });
      const u = os && url(best[os]);
      if (u) document.getElementById("get").href = u;
    })
    .catch(() => {});

  const here = location.href.split("#")[0];
  const text = "Pelican Down: a download manager for Windows, macOS and Linux";
  const share = {
    x: `https://twitter.com/intent/tweet?url=${encodeURIComponent(here)}&text=${encodeURIComponent(text)}`,
    reddit: `https://www.reddit.com/submit?url=${encodeURIComponent(here)}&title=${encodeURIComponent(text)}`,
    bluesky: `https://bsky.app/intent/compose?text=${encodeURIComponent(text + " " + here)}`,
    linkedin: `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(here)}`,
  };
  document.querySelectorAll("[data-share]").forEach(a => {
    a.href = share[a.dataset.share];
    a.target = "_blank";
    a.rel = "noopener";
  });
  // the moon shows in dark, the sun in light; the choice is remembered
  const root = document.documentElement, toggle = document.getElementById("theme"), tint = document.querySelector('meta[name="theme-color"]');
  const show = t => {
    root.dataset.theme = t;
    const next = t === "dark" ? "light" : "dark";
    toggle.setAttribute("aria-label", `Switch to ${next} theme`);
    toggle.title = `Switch to ${next} theme`;
    tint.content = t === "dark" ? "#121316" : "#f2f1ee";
  };
  show(root.dataset.theme || "dark");
  toggle.addEventListener("click", () => {
    const t = root.dataset.theme === "dark" ? "light" : "dark";
    show(t);
    try { localStorage.setItem("theme", t); } catch (e) {}
  });

  const copy = document.getElementById("copy");
  copy.addEventListener("click", () => {
    navigator.clipboard.writeText(here).then(() => {
      copy.lastElementChild.textContent = "Copied";
      setTimeout(() => (copy.lastElementChild.textContent = "Copy link"), 1600);
    });
  });
})();

// Motion. Every part has a fallback:
// with reduced motion, or without script, the page is complete and nothing is hidden.
(() => {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduce) return;

  // Smooth scrolling (Lenis, lerp 0.12, anchors on). It sends normal scroll events,
  // so the ruler and the header keep working.
  if (window.Lenis) {
    const lenis = new Lenis({ anchors: true, lerp: 0.12 });
    window.__lenis = lenis;
    const raf = t => { lenis.raf(t); requestAnimationFrame(raf); };
    requestAnimationFrame(raf);
  }

  // Reveal on load and on scroll. The script sets the hidden state itself, so a script failure hides nothing.
  if (!("IntersectionObserver" in window)) return;
  // The same blocks as the main site: the hero text lines and picture, every block of a section
  // except its bar, and the cards.
  const groups = [".hero .copy > *", ".hero .art", ".section > :not(.sbar)", ".grid > .card", ".lineup > .app"];
  const targets = [...new Set(groups.flatMap(g => [...document.querySelectorAll(g)]))];
  targets.forEach(el => el.classList.add("reveal"));
  document.documentElement.classList.add("motion");
  const io = new IntersectionObserver(entries => {
    let step = 0;
    entries
      .filter(e => e.isIntersecting || e.boundingClientRect.top < 0)
      .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top || a.boundingClientRect.left - b.boundingClientRect.left)
      .forEach(e => {
        const el = e.target;
        io.unobserve(el);
        if (!e.isIntersecting) { // above the view: show at once, with no motion
          el.style.transition = "none";
          el.classList.add("seen");
        } else { // blocks that enter together come 70ms apart, 6 steps at most
          el.style.transitionDelay = Math.min(step++, 5) * 70 + "ms";
          el.classList.add("seen");
        }
      });
  }, { threshold: 0.12 });
  targets.forEach(el => io.observe(el));
})();

// The brand shows PD. At the top of the page and while scrolling up, it shows the full name.
(() => {
  const header = document.querySelector(".site-header");
  if (!header) return;
  let lastY = scrollY;
  const brand = () => {
    const y = scrollY;
    if (y <= 8 || y < lastY - 2) header.setAttribute("data-expanded", "");
    else if (y > lastY + 2) header.removeAttribute("data-expanded");
    lastY = y;
  };
  addEventListener("scroll", brand, { passive: true });
  brand();
})();

// Mark the link of the section on screen as current.
(() => {
  const links = [...document.querySelectorAll('.links a[data-section]')];
  const targets = links.map(a => ({ a, el: document.getElementById(a.dataset.section) })).filter(t => t.el);
  if (!targets.length) return;
  let ticking = false;
  const mark = () => {
    ticking = false;
    const line = window.scrollY + window.innerHeight / 2;
    let on = -1;
    targets.forEach((t, i) => { if (t.el.getBoundingClientRect().top + window.scrollY <= line) on = i; });
    targets.forEach((t, i) => (i === on ? t.a.setAttribute("aria-current", "location") : t.a.removeAttribute("aria-current")));
  };
  addEventListener("scroll", () => { if (!ticking) { ticking = true; requestAnimationFrame(mark); } }, { passive: true });
  mark();
})();
