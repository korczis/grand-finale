// Alpine components of the site: theme toggle and search (index loaded on first open), the
// sidebar drawer bridge and the code-window frames. Registered before Alpine starts.
(() => {
  const base = () => document.body.dataset.base || '/';

  // The language switch keeps what the URL carries beyond the page (a simulation step, an anchor).
  document.addEventListener('click', (e) => {
    const a = e.target.closest && e.target.closest('a[data-lang-switch]');
    if (!a || (!location.search && !location.hash)) return;
    const url = new URL(a.href);
    url.search = location.search;
    url.hash = location.hash;
    a.href = url.href;
  });

  // Code blocks scroll sideways on a phone; a keyboard reaches a scrollable region (WCAG 2.1.1).
  document.addEventListener('DOMContentLoaded', () => {
    // Every code block (a configuration example, a policy, a trace) becomes a macOS-style window:
    // traffic lights, its language, a copy button. A template's own surface classes give way to
    // the window's dark surface, so every block on every page reads the same.
    const say = document.documentElement.lang === 'cs'
      ? { code: 'Kód', copy: 'Kopírovat', label: 'Kopírovat kód', done: 'Zkopírováno', failed: 'Nešlo zkopírovat: označeno' }
      : { code: 'Code', copy: 'Copy', label: 'Copy the code', done: 'Copied', failed: 'Copy failed: selected' };
    for (const pre of document.querySelectorAll('main pre')) {
      const lang = pre.dataset.lang || pre.querySelector('code')?.dataset.lang || 'text';
      pre.classList.remove(...[...pre.classList].filter((c) => /^(bg-|border|rounded|text-(heading|body))/.test(c)));
      pre.classList.add('bg-[#0d1117]', 'text-[#e6edf3]');
      pre.tabIndex = 0;
      pre.setAttribute('role', 'region');
      pre.setAttribute('aria-label', `${say.code} (${lang})`);
      const frame = document.createElement('figure');
      frame.className = 'not-format my-6 overflow-hidden rounded-base border border-[#30363d] bg-[#0d1117] shadow-xl';
      const bar = document.createElement('figcaption');
      bar.className = 'flex items-center gap-2 border-b border-[#30363d] bg-[#161b22] px-3';
      bar.innerHTML =
        '<span class="h-3 w-3 rounded-full bg-[#ff5f57]"></span><span class="h-3 w-3 rounded-full bg-[#febc2e]"></span>' +
        '<span class="h-3 w-3 rounded-full bg-[#28c840]"></span>' +
        `<span class="ms-2 flex-1 font-mono text-sm text-[#8b949e]">${lang}</span>`;
      const copy = document.createElement('button');
      copy.type = 'button';
      copy.className = 'min-h-11 min-w-11 rounded-base px-2 text-sm text-[#c9d1d9] hover:bg-[#30363d]';
      copy.textContent = say.copy;
      copy.setAttribute('aria-label', `${say.label} (${lang})`);
      copy.addEventListener('click', async () => {
        // A refused clipboard (no permission, no focus) says so and selects the code instead,
        // so the reader can copy it by hand.
        try {
          await navigator.clipboard.writeText(pre.innerText);
          copy.textContent = say.done;
        } catch {
          copy.textContent = say.failed;
          getSelection().selectAllChildren(pre);
        }
        setTimeout(() => (copy.textContent = say.copy), 1500);
      });
      bar.append(copy);
      pre.replaceWith(frame);
      pre.classList.add('m-0', 'rounded-none', 'p-4');
      frame.append(bar, pre);
    }
  });

  // The sidebar is a Flowbite drawer on phones and, where it says data-persistent="lg", a rail
  // from lg up (the full-bleed landing keeps the drawer at every width). Flowbite marks it
  // aria-hidden on init and leaves that on a visible rail (axe aria-hidden-focus): on a rail drop
  // aria-hidden and inert; a closed drawer is inert. Each attribute is
  // written only when its value changes, or the observer would fire on its own writes forever.
  document.addEventListener('DOMContentLoaded', () => {
    const drawer = document.getElementById('sidebar');
    if (!drawer) return;
    const wide = window.matchMedia('(min-width: 1024px)');
    const sync = () => {
      if (wide.matches && drawer.dataset.persistent === 'lg') {
        if (drawer.hasAttribute('aria-hidden')) drawer.removeAttribute('aria-hidden');
        if (drawer.inert) drawer.inert = false;
        return;
      }
      const closed = drawer.getAttribute('aria-modal') !== 'true';
      if (drawer.inert !== closed) drawer.inert = closed;
    };
    new MutationObserver(sync).observe(drawer, { attributes: true, attributeFilter: ['aria-hidden', 'aria-modal'] });
    wide.addEventListener('change', sync);
    sync();
  });

  document.addEventListener('alpine:init', () => {
    const Alpine = window.Alpine;

    Alpine.data('theme', () => ({
      dark: document.documentElement.classList.contains('dark'),
      toggle() {
        this.dark = !this.dark;
        document.documentElement.classList.toggle('dark', this.dark);
        try {
          localStorage.setItem('color-theme', this.dark ? 'dark' : 'light');
        } catch (e) {}
        window.dispatchEvent(new CustomEvent('gf:theme'));
      },
    }));

    Alpine.data('search', () => ({
      shown: false,
      ready: false,
      q: '',
      docs: [],
      async open() {
        this.shown = true;
        this.$nextTick(() => this.$refs.q.focus());
        if (this.ready) return;
        const res = await fetch(`${base()}search_index.${document.documentElement.lang || 'en'}.json`);
        this.docs = await res.json();
        this.ready = true;
      },
      close() {
        this.shown = false;
      },
      get results() {
        const terms = this.q.toLowerCase().split(/\s+/).filter(Boolean);
        if (!terms.length) return [];
        return this.docs
          .map((d) => {
            const title = (d.title || '').toLowerCase();
            const body = `${d.description || ''} ${d.body || ''}`.toLowerCase();
            let score = 0;
            for (const t of terms) {
              if (title.includes(t)) score += 5;
              else if (body.includes(t)) score += 1;
              else return null;
            }
            const text = `${d.description || ''} ${d.body || ''}`;
            const at = Math.max(0, text.toLowerCase().indexOf(terms[0]) - 40);
            return { path: d.url, title: d.title, score, snippet: text.slice(at, at + 140).trim() };
          })
          .filter(Boolean)
          .sort((a, b) => b.score - a.score)
          .slice(0, 20);
      },
    }));
  });
})();
