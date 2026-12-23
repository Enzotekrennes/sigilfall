// Starts the game: sets the language of the page, checks that the browser
// has WebAssembly, then loads the compiled game, which takes over from
// there (src/page.rs). A failure on the way shows its message in the page.

const root = document.documentElement;

// The language of the address if it gives one, else the browser's: the same
// choice the game makes, so that a message shown before it runs is in the
// right language.
const asked = new URLSearchParams(location.search).get('lang')?.toLowerCase();
const language = asked === 'en' || asked === 'fr' ? asked : navigator.language;
root.lang = language?.toLowerCase().startsWith('fr') ? 'fr' : 'en';

if (typeof WebAssembly === 'object') {
	try {
		const { default: start } = await import('./sigilfall.js?v=__VERSION__');
		root.dataset.state = 'game';
		await start({ module_or_path: new URL('sigilfall_bg.wasm?v=__VERSION__', import.meta.url) });
	} catch (error) {
		console.error(error);
		root.dataset.state = 'failed';
	}
} else {
	root.dataset.state = 'unsupported';
}
