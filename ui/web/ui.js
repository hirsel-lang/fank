// fank observatory page script: the Hirsel site's theme toggle, and the headers the page's
// Datastar requests carry.
(() => {
  const root = document.documentElement, os = matchMedia('(prefers-color-scheme: dark)');
  const COLOR = { light: '#FBF6EC', dark: '#141311' };
  const saved = () => {
    try {
      const m = document.cookie.match(/(?:^|;\s*)hirsel_theme=(dark|light)(?:;|$)/);
      if (m) return m[1];
      const v = localStorage.getItem('hirsel-theme');
      if (v === 'dark' || v === 'light') return v;
    } catch (e) {}
    return null;
  };
  const label = t => t === 'dark' ? 'Switch to light theme' : 'Switch to dark theme';
  function apply(t) {
    root.dataset.theme = t; root.style.colorScheme = t;
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.content = COLOR[t];
    document.querySelectorAll('.theme-tg').forEach(b => { b.setAttribute('aria-label', label(t)); b.title = label(t); });
  }
  function store(t) {
    try { localStorage.setItem('hirsel-theme', t); } catch (e) {}
    document.cookie = 'hirsel_theme=' + t + '; path=/; max-age=31536000; SameSite=Lax'
      + (location.protocol === 'https:' ? '; Secure' : '');
  }
  const wire = () => {
    apply(root.dataset.theme === 'dark' ? 'dark' : 'light');
    document.querySelectorAll('.theme-tg').forEach(b => b.addEventListener('click', () => {
      const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
      store(next); apply(next);
    }));
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', wire); else wire();
  os.addEventListener('change', () => { if (!saved()) apply(os.matches ? 'dark' : 'light'); });
  addEventListener('storage', e => { if (e.key === 'hirsel-theme' && (e.newValue === 'dark' || e.newValue === 'light')) apply(e.newValue); });

  // Development sign-in until the session cookie lands (docs/SPEC.md §6.5): `?as=<name>`
  // keeps a bearer name for this tab; `?as=` signs out. Anonymous pages read without it.
  const page = new URLSearchParams(location.search);
  try {
    if (page.has('as')) {
      const who = page.get('as');
      if (who) sessionStorage.setItem('fank-as', who); else sessionStorage.removeItem('fank-as');
    }
  } catch (e) {}
  let who = null;
  try { who = sessionStorage.getItem('fank-as'); } catch (e) {}
  const auth = who ? { Authorization: 'Bearer ' + who } : {};
  window.fankWho = who;
  // Each action is a keyed operation (§6.6): one Runner stream per page load (a millisecond
  // timestamp and 64 random bits), and the next position for each action, counted from 0.
  // Datastar's own retry of one request resends the same key, so it runs once.
  const stream = Date.now().toString(16).padStart(16, '0') +
    Array.from(crypto.getRandomValues(new Uint8Array(8)), b => b.toString(16).padStart(2, '0')).join('');
  let next = 0;
  window.act = () => ({ headers: { ...auth, 'Idempotency-Key': `"${stream}.${next++}"` } });
  // A live region reconnects whenever its stream ends: after a reset the Runner sends the
  // route's withdrawal event and closes, and the next connection starts with a fresh image.
  window.live = () => ({ headers: auth, retry: 'always', retryInterval: 300, retryMaxWait: 5000, retryMaxCount: 100000 });
  // A view over `place.subscription_read_bytes` is refused before headers with a typed 503
  // (docs/SPEC.md §6.4). Its region (`/live/<id>` patches `#<id>`) says so and stays put: the
  // refusal reaches Datastar as a 204, which it neither renders nor retries.
  const plain = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const res = await plain(input, init);
    if (res.status !== 503) return res;
    const m = new URL(input instanceof Request ? input.url : String(input), location.href).pathname.match(/^\/live\/([a-z]+)$/);
    if (!m) return res;
    let why = null;
    try { why = await res.clone().json(); } catch (e) {}
    if (!why || why.refused !== 'subscription_read_bytes') return res;
    refused(m[1], why);
    return new Response(null, { status: 204 });
  };
  const size = n => n >= 1048576 ? (n / 1048576).toFixed(1) + ' MiB' : n >= 1024 ? Math.round(n / 1024) + ' KiB' : n + ' B';
  function refused(id, why) {
    const el = document.getElementById(id);
    if (!el) return;
    const box = document.createElement('div');
    box.className = 'refused';
    box.setAttribute('role', 'status');
    const head = document.createElement('b');
    head.textContent = 'Too large to keep live';
    const body = document.createElement('p');
    body.textContent = `This view holds ${size(why.actual)}; the place allows ${size(why.limit)} for one live view (place.subscription_read_bytes). Narrow the view or raise the setting, then reload.`;
    box.append(head, body);
    el.replaceChildren(box);
  }
  const show = () => document.querySelectorAll('[data-who]').forEach(el => {
    el.innerHTML = who ? 'signed in as <b></b>' : 'anonymous · read only';
    if (who) el.querySelector('b').textContent = who;
  });
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', show); else show();
})();
