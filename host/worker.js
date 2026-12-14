// Serve the built web app as static files.
//
// Ledge needs no server code: the page and the WebAssembly engine are the whole
// program. This worker only hands the files to the visitor.

export default {
  async fetch(request, env) {
    const response = await env.ASSETS.fetch(request);
    // The page must reload fresh, so a new version is picked up.
    const headers = new Headers(response.headers);
    if ((headers.get('content-type') || '').includes('text/html')) {
      headers.set('Cache-Control', 'no-cache');
    }
    return new Response(response.body, { status: response.status, headers });
  },
};
