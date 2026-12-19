// The tests of a verification run (gf/verification-run.html), filtered by outcome and by name. The
// table lists every test without JavaScript; this only hides rows, and keeps the filter in the URL
// (?outcome=, ?q=) so a filtered view can be linked. An outcome the page does not offer is ignored.
document.addEventListener('alpine:init', () => {
  window.Alpine.data('gfOutcomes', () => ({
    outcome: '',
    q: '',
    shown: 0,
    init() {
      const asked = new URLSearchParams(location.search);
      const offered = [...this.$root.querySelectorAll('[data-filter-outcome]')].map((b) => b.dataset.filterOutcome);
      if (offered.includes(asked.get('outcome'))) this.outcome = asked.get('outcome');
      this.q = asked.get('q') || '';
      this.apply();
      this.$watch('q', () => this.apply());
    },
    pick(outcome) {
      this.outcome = outcome;
      this.apply();
    },
    apply() {
      const plain = (t) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
      const words = plain(this.q).split(/\s+/).filter(Boolean);
      this.shown = 0;
      for (const row of this.$root.querySelectorAll('[data-test-row]')) {
        // A long name is cut in the table; its whole id is searched.
        const text = plain(`${row.dataset.testId} ${row.textContent}`);
        row.hidden = (this.outcome !== '' && row.dataset.outcomeCode !== this.outcome) || !words.every((w) => text.includes(w));
        if (!row.hidden) this.shown += 1;
      }
      const url = new URL(location.href);
      for (const [key, value] of [['outcome', this.outcome], ['q', this.q.trim()]]) {
        if (value) url.searchParams.set(key, value);
        else url.searchParams.delete(key);
      }
      history.replaceState(history.state, '', url);
    },
  }));
});
