// Runs before first paint (loaded from app.html). Applies the theme stored by the shell so a
// light-theme user never sees a dark flash. Dark is the default. Keep this file tiny.
(function () {
	try {
		var t = localStorage.getItem('pf.theme');
		if (t === 'auto' || t === null) {
			t = window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
		}
		if (t === 'light' || t === 'dark') document.documentElement.setAttribute('data-theme', t);
	} catch (e) {
		// Storage can be blocked. Dark stays.
	}
})();
