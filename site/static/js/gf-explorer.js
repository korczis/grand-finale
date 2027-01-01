// Swagger UI over the site's own OpenAPI file, on the API page. Nothing of it is fetched before a
// reader opens it: gf-console.js imports this module on the click. The API is a set of static files,
// so the explorer reads them and does nothing else: only GET is offered, and a request that is not
// a GET of a file on this site is refused before it leaves the page.
const script = (src) => new Promise((resolve, reject) => {
  const el = Object.assign(document.createElement('script'), { src });
  el.onload = resolve;
  el.onerror = () => reject(new Error(src));
  document.head.append(el);
});

const style = (href) => new Promise((resolve, reject) => {
  const el = Object.assign(document.createElement('link'), { rel: 'stylesheet', href });
  el.onload = resolve;
  el.onerror = () => reject(new Error(href));
  document.head.append(el);
});

/** The address when it is a file of this site; anything else is refused. */
export function own(address, from = document.baseURI) {
  const url = new URL(address, from);
  if (url.origin !== window.location.origin) throw new Error(`refused: ${url.origin}`);
  return url.href;
}

/** What Swagger UI may send: a GET to this site. */
export function guard(request) {
  if ((request.method ?? 'GET').toUpperCase() !== 'GET') throw new Error(`refused: ${request.method}`);
  return Object.assign(request, { url: own(request.url) });
}

/** The document as this copy of the site serves it: its server is the folder it was read from, and
    each schema it names in another file has its full address. Swagger UI draws only the dialect of
    OpenAPI itself, which holds everything the file's own dialect does, so the file's is left out. */
export function here(doc, address) {
  const at = (v) => {
    if (Array.isArray(v)) return v.map(at);
    if (!v || typeof v !== 'object') return v;
    return Object.fromEntries(Object.entries(v).map(([k, x]) => [
      k, k === '$ref' && typeof x === 'string' && !x.startsWith('#') ? own(x, address) : at(x)]));
  };
  const { jsonSchemaDialect, ...rest } = doc;
  return { ...at(rest), servers: [{ url: new URL('.', address).href.replace(/\/$/, '') }] };
}

// The page already says what the API is and where it is served from; Swagger UI would say it again.
const quiet = () => ({ wrapComponents: { InfoContainer: () => () => null, ServersContainer: () => () => null } });

/** A code window may scroll, so the keyboard must reach it (WCAG 2.1.1); a list of a parameter's
 * values is named by the parameter (WCAG 4.1.2). */
const reachable = (node) => {
  for (const pre of node.querySelectorAll('pre:not([tabindex])')) pre.tabIndex = 0;
  for (const field of node.querySelectorAll('[data-param-name] :is(select, input):not([aria-label])')) {
    field.setAttribute('aria-label', field.closest('[data-param-name]').dataset.paramName);
  }
};

/** Draws the explorer into `node`; resolves when its operations are there. */
export async function open(node, files) {
  const address = own(files.spec);
  const [reply] = await Promise.all([fetch(address), script(own(files.script)), style(own(files.style))]);
  if (!reply.ok) throw new Error(`${reply.status} ${address}`);
  const spec = here(await reply.json(), address);
  new MutationObserver(() => reachable(node)).observe(node, { childList: true, subtree: true });
  await new Promise((resolve) => {
    window.SwaggerUIBundle({
      domNode: node,
      spec,
      plugins: [quiet],
      validatorUrl: null,
      queryConfigEnabled: false,
      supportedSubmitMethods: ['get'],
      docExpansion: 'none',
      syntaxHighlight: { activated: false },
      defaultModelsExpandDepth: -1,
      requestInterceptor: guard,
      onComplete: resolve,
    });
  });
}
