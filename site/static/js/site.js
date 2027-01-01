// The site's shell: the theme toggle, the finder (its index loads on first open), the sidebar
// drawer bridge, the way back to a scenario and the code-window frames. Registered before Alpine starts.
(() => {
  // data-base is relative (scripts/relativize.mjs); resolved against the page, it is an absolute
  // address that fetch, import() and a Worker read alike, whatever the host (I0490).
  const base = () => new URL(document.body.dataset.base || './', document.baseURI).href;

  // The language switch keeps what the URL carries beyond the page (a simulation step, an anchor).
  document.addEventListener('click', (e) => {
    const a = e.target.closest && e.target.closest('a[data-lang-switch]');
    if (!a || (!location.search && !location.hash)) return;
    const url = new URL(a.href);
    url.search = location.search;
    // A section whose anchor is a word has its twin's name on it.
    const here = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1)));
    url.hash = here && here.dataset.altId ? here.dataset.altId : location.hash;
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
    // A table of a text scrolls in its own box on a narrow screen, so it takes the focus too.
    for (const table of document.querySelectorAll('main .format table')) table.tabIndex = 0;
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

  // Flowbite owns the drawer and backdrop. The shell keeps keyboard focus and the
  // accessibility state in sync when the same drawer becomes a persistent desktop rail.
  document.addEventListener('DOMContentLoaded', () => {
    const drawer = document.getElementById('sidebar');
    const toggle = document.querySelector('[data-drawer-toggle="sidebar"]');
    const close = drawer.querySelector('[data-drawer-hide="sidebar"]');
    const scroll = drawer.querySelector('[data-sidebar-scroll]');
    const background = [...document.querySelectorAll('body > nav, #main-content, body > a[href="#main"]')];
    const wide = window.matchMedia('(min-width: 1024px)');
    let wasOpen = false;
    // The browser may drop the focus of a link that narrowing hides before the change is announced,
    // so the sidebar remembers that it held it.
    let held = false;
    document.addEventListener('focusin', (event) => { held = drawer.contains(event.target); });

    const revealCurrent = () => {
      const current = scroll.querySelector('[aria-current="page"]');
      if (!current) return;
      const frame = scroll.getBoundingClientRect();
      const item = current.getBoundingClientRect();
      if (item.top < frame.top || item.bottom > frame.bottom) {
        scroll.scrollTop += item.top - frame.top - 12;
      }
    };
    const sync = () => {
      const open = !wide.matches && drawer.getAttribute('aria-modal') === 'true';
      if (wide.matches && drawer.hasAttribute('aria-hidden')) drawer.removeAttribute('aria-hidden');
      drawer.inert = !wide.matches && !open;
      toggle.setAttribute('aria-expanded', String(open));
      for (const element of background) element.inert = open;
      if (open && !wasOpen) {
        revealCurrent();
        close.focus({ preventScroll: true });
      } else if (wasOpen && !open) {
        if (wide.matches) {
          const current = scroll.querySelector('[aria-current="page"]') || scroll.querySelector('a');
          current.focus({ preventScroll: true });
        } else {
          toggle.focus({ preventScroll: true });
        }
      }
      wasOpen = open;
    };

    new MutationObserver(sync).observe(drawer, { attributes: true, attributeFilter: ['aria-hidden', 'aria-modal'] });
    wide.addEventListener('change', () => {
      if (wide.matches && drawer.getAttribute('aria-modal') === 'true') {
        window.FlowbiteInstances.getInstance('Drawer', 'sidebar').hide();
      } else if (!wide.matches && held) {
        toggle.focus({ preventScroll: true });
      }
      sync();
      if (wide.matches) revealCurrent();
    });
    drawer.addEventListener('keydown', (event) => {
      if (!wasOpen || event.key !== 'Tab') return;
      const last = [...scroll.querySelectorAll('a[href]')].at(-1);
      const from = document.activeElement;
      if ((event.shiftKey && from === close) || (!event.shiftKey && from === last)) {
        event.preventDefault();
        (event.shiftKey ? last : close).focus();
      }
    });
    drawer.addEventListener('click', (event) => {
      if (wasOpen && event.target.closest('a[href]') && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
        window.FlowbiteInstances.getInstance('Drawer', 'sidebar').hide();
      }
    });
    sync();
    if (wide.matches) revealCurrent();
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

    // Narrows the lists inside it as the reader types, without accents or case; a group left with
    // nothing to show goes too.
    Alpine.data('filter', () => ({
      q: '',
      shown: 0,
      init() {
        this.apply();
        this.$watch('q', () => this.apply());
      },
      apply() {
        const plain = (t) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
        const words = plain(this.q).split(/\s+/).filter(Boolean);
        this.shown = 0;
        for (const group of this.$root.querySelectorAll('[data-filter-group]')) {
          let kept = 0;
          for (const item of group.querySelectorAll('[data-filter-item]')) {
            const text = plain(item.textContent);
            item.hidden = !words.every((w) => text.includes(w));
            if (!item.hidden) kept += 1;
          }
          group.hidden = kept === 0;
          this.shown += kept;
        }
      },
    }));

    Alpine.data('search', finder);
  });

  // ------------------------------------------------------------------------------------------
  // The finder: pages and connectors from gen/nav/search.<lang>.json (derived from the same
  // registries as the pages), grouped by kind and direction, then, when no name or word matches,
  // the full text index. Both load on use. Nothing a reader types leaves the page.

  // Lower case, no diacritics, one word per hyphenated word: "E-mailová" and "email" meet.
  const fold = (t) => (t || '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
    .replace(/(?<=\p{L})-(?=\p{L})/gu, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  const LIMIT = 6;
  const starts = (hay, term) => ` ${hay}`.includes(` ${term}`);

  // How well one entry answers: an exact name, then a name in the other language, a word or a
  // provider it answers to, its name's words, its description. `need` is how many of the words
  // must be answered.
  function score(e, q, terms, need) {
    if (e.name === q) return 100;
    if (e.alias.includes(q)) return 80;
    let sum = 0;
    let met = 0;
    for (const t of terms) {
      const worth = starts(e.name, t) ? 10 : e.alias.some((a) => starts(a, t)) ? 7 : starts(e.about, t) ? 2 : 0;
      sum += worth;
      met += worth > 0;
    }
    return met < need ? 0 : sum / terms.length + (starts(e.name, q) ? 20 : 0);
  }

  const prepared = (e) => ({
    ...e,
    name: fold(e.title),
    alias: `${e.names || ''} · ${e.words || ''}`.split(' · ').map(fold).filter(Boolean),
    about: fold(`${e.text} ${e.note || ''} ${e.trail || ''}`),
  });

  function finder() {
    const { more, ...kinds } = JSON.parse(document.querySelector('[data-find-kinds]').textContent);
    const order = Object.keys(kinds);
    const lang = document.documentElement.lang;
    const load = async (file) => (await fetch(base() + file)).json();
    return {
      ready: false,
      failed: false,
      q: '',
      docs: [],
      stop: [],
      texts: null,
      async open() {
        if (document.getElementById('sidebar').getAttribute('aria-modal') === 'true') return;
        if (!this.$refs.box.open) this.$refs.box.showModal();
        this.$refs.q.focus();
        if (this.ready) return;
        this.failed = false;
        try {
          const index = await load(`gen/nav/search.${lang}.json`);
          this.docs = index.entries.map(prepared);
          this.stop = index.stop.map(fold);
          this.ready = true;
        } catch (e) {
          this.failed = true;
        }
      },
      close() {
        this.$refs.box.close();
      },
      slash(e) {
        if (e.target.closest('input, textarea, select, [contenteditable]')) return;
        e.preventDefault();
        this.open();
      },
      // Down and Up walk the results and come back to the field, Enter in the field opens the best
      // one; the rest is the browser's.
      keys(e) {
        if (e.key === 'Enter' && e.target === this.$refs.q) {
          e.preventDefault();
          if (this.total) this.$refs.box.querySelector('[data-find-group] [data-hit]')?.click();
        }
        // A search field keeps the first Escape for itself (it clears the text): here it closes.
        if (e.key === 'Escape') {
          e.preventDefault();
          this.close();
        }
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
        const stops = [this.$refs.q, ...this.$refs.box.querySelectorAll('[data-hit], [data-ask]')].filter((x) => x.offsetParent);
        const at = stops.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : -1);
        if (!stops[at]) return;
        e.preventDefault();
        stops[at].focus();
      },
      get groups() {
        const q = fold(this.q);
        if (!q || !this.ready) return [];
        // A question is asked in whole sentences: its small words say nothing about the answer.
        const said = q.split(' ');
        const telling = said.filter((t) => !this.stop.includes(t));
        const terms = telling.length ? telling : said;
        const found = this.answers(q, terms, terms.length);
        if (found.length) return found;
        // Nothing answers every word: the text may, else whatever answers at least half of them.
        const told = this.mentions(q, terms);
        return told.length || terms.length < 2 ? told : this.answers(q, terms, Math.ceil(terms.length / 2));
      },
      answers(q, terms, need) {
        const by = new Map();
        for (const e of this.docs) {
          const s = score(e, q, terms, need);
          if (s) by.set(e.t, [...(by.get(e.t) || []), { ...e, s }]);
        }
        const found = [...by].map(([t, all]) => {
          all.sort((a, b) => b.s - a.s);
          const rest = all.length > LIMIT && more[t];
          return {
            t, label: kinds[t], n: all.length, best: all[0].s, hits: all.slice(0, LIMIT)
              .map((h) => ({ ...h, path: base() + h.path })),
            more: rest ? `${rest}?q=${encodeURIComponent(this.q.trim())}` : '',
          };
        });
        // Catalogue filters repeat what the connectors already say, so they close the list.
        found.sort((a, b) => (a.t === 'filter') - (b.t === 'filter') || b.best - a.best
          || order.indexOf(a.t) - order.indexOf(b.t));
        return found;
      },
      // The full text, read only when no name, word or description answers.
      mentions(q, terms) {
        if (!this.texts) {
          this.texts = [];
          load(`search_index.${lang}.json`).then((docs) => {
            this.texts = docs.map((d) => ({ d, hay: fold(`${d.title} ${d.description} ${d.body}`) }));
          }, () => { this.failed = true; });
        }
        const hits = this.texts.filter((x) => terms.every((t) => starts(x.hay, t))).slice(0, LIMIT)
          .map(({ d }) => ({ path: d.url, title: d.title, text: d.description }));
        return hits.length ? [{ t: 'body', label: kinds.body, n: hits.length, hits, more: '' }] : [];
      },
      get total() {
        return this.groups.reduce((sum, g) => sum + g.n, 0);
      },
    };
  }

  // ------------------------------------------------------------------------------------------
  // Keeping the thread: a detail page leads back to the scenario or the simulation step it was
  // opened from. Only the address of that page of this site is kept, for this tab.
  const THREAD = 'gf:thread';
  const ask = (f) => { try { return f(); } catch (e) { return null; } };

  // A link to a step the simulation does not have opens its start and says so (before the player
  // reads the address).
  const story = document.querySelector('[data-story]');
  const wanted = new URLSearchParams(location.search).get('step');
  if (story && wanted !== null && !story.querySelector(`[data-step="${CSS.escape(wanted)}"]`)) {
    history.replaceState(null, '', location.pathname);
    document.querySelector('[data-step-missing]').hidden = false;
  } else if (story && wanted !== null && location.hash === `#s${wanted}`) {
    // Without a script the anchor leads to the step's record; with one the player opens on it, and
    // the anchor would scroll the page past the player: it returns once the page stands.
    const whole = location.href;
    history.replaceState(history.state, '', location.pathname + location.search);
    addEventListener('load', () => setTimeout(() => {
      if (location.href === whole.split('#')[0]) history.replaceState(history.state, '', whole);
    }));
  }

  document.addEventListener('DOMContentLoaded', () => {
    const find = document.querySelector('[data-find]');
    find.hidden = false;
    find.addEventListener('click', () => {
      window.FlowbiteInstances.getInstance('Drawer', 'sidebar').hide();
      // The drawer gives the page back first; the finder then takes the focus.
      setTimeout(() => window.dispatchEvent(new CustomEvent('gf:find')));
    });

    const scenario = document.querySelector('[data-thread]');
    if (scenario) {
      addEventListener('pagehide', () => ask(() => sessionStorage.setItem(THREAD, JSON.stringify({
        path: location.pathname + location.search,
        lang: document.documentElement.lang,
        title: scenario.dataset.thread,
        step: new URLSearchParams(location.search).get('step'),
      }))));
      return;
    }
    const bar = document.querySelector('[data-back]');
    // A page that explains no part of a scenario ends the journey.
    if (!bar) ask(() => sessionStorage.removeItem(THREAD));
    const from = bar && ask(() => JSON.parse(sessionStorage.getItem(THREAD)));
    if (!from || from.lang !== document.documentElement.lang) return;
    const home = new URL(base(), location.href);
    // Resolved first: on a site served at the root every path starts with '/', and so does a
    // protocol-relative '//elsewhere' (I0473).
    const to = new URL(String(from.path), location.href);
    if (to.origin !== location.origin || !to.pathname.startsWith(home.pathname)) return;
    const link = bar.querySelector('a');
    link.href = to.pathname + to.search;
    link.textContent = `← ${from.step ? bar.dataset.backStep.replace('{n}', from.step) : bar.dataset.back}: ${from.title}`;
    bar.hidden = false;
  });
})();
