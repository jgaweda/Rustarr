// A static SPA: no server rendering, no prerendering. adapter-static writes the fallback
// index.html and the host serves it for every app URL.
export const ssr = false;
export const prerender = false;
export const trailingSlash = 'never';
