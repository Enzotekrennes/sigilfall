// Builds the version of the game played in the browser, into
// `site/public/web/` (ignored by git): the page of
// `crates/sigilfall-web/page/`, the compiled game and the licences of the
// crates it is made of. Run it with `npm run build:web`; the docs workflow
// does so before building the site, which serves the folder at
// /sigilfall/web/.
//
// Needs the Rust target wasm32-unknown-unknown and `wasm-bindgen` in the very
// version of the crate in Cargo.lock; says how to get each one when missing.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const siteDir = join(dirname(fileURLToPath(import.meta.url)), '..');
const rootDir = join(siteDir, '..');
const pageDir = join(rootDir, 'crates', 'sigilfall-web', 'page');
const outputDir = join(siteDir, 'public', 'web');
const target = 'wasm32-unknown-unknown';

/** Runs a program from the root of the workspace and returns what it prints; its errors go to the terminal. */
function run(program, args) {
	return execFileSync(program, args, {
		cwd: rootDir,
		encoding: 'utf8',
		maxBuffer: 64 * 1024 * 1024,
		stdio: ['ignore', 'pipe', 'inherit'],
	});
}

/** Fails unless the installed `wasm-bindgen` is the version Cargo.lock asks for: another one refuses the file or, worse, misreads it. */
function checkWasmBindgen() {
	const lock = readFileSync(join(rootDir, 'Cargo.lock'), 'utf8');
	const wanted = lock.match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)?.[1];
	if (!wanted) throw new Error('Cargo.lock has no wasm-bindgen: is sigilfall-web still in the workspace?');
	let installed;
	try {
		installed = run('wasm-bindgen', ['--version']).trim().split(' ')[1];
	} catch {
		installed = 'none';
	}
	if (installed !== wanted) {
		throw new Error(
			`wasm-bindgen ${wanted} is needed, found ${installed}. Install it with ` +
				`\`cargo install wasm-bindgen-cli --version ${wanted} --locked\`, or from ` +
				`https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/${wanted}`,
		);
	}
}

/** Compiles the game and writes `sigilfall.js` and `sigilfall_bg.wasm` in the output folder. */
function compile() {
	run('cargo', ['build', '--locked', '--profile', 'web', '--target', target, '--package', 'sigilfall-web']);
	const { target_directory: targetDir } = JSON.parse(
		run('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1']),
	);
	run('wasm-bindgen', [
		join(targetDir, target, 'web', 'sigilfall-web.wasm'),
		...['--target', 'web', '--no-typescript', '--out-name', 'sigilfall', '--out-dir', outputDir],
	]);
}

/** Copies the page, its __VERSION__ replaced by a fingerprint of the build, so a browser never mixes two versions from its cache. */
function writePage() {
	const hash = createHash('sha256');
	for (const file of ['sigilfall.js', 'sigilfall_bg.wasm']) hash.update(readFileSync(join(outputDir, file)));
	const pageFiles = readdirSync(pageDir);
	for (const file of pageFiles) hash.update(readFileSync(join(pageDir, file)));
	const version = hash.digest('hex').slice(0, 12);
	for (const file of pageFiles) {
		cpSync(join(pageDir, file), join(outputDir, file));
		const text = readFileSync(join(outputDir, file), 'utf8');
		writeFileSync(join(outputDir, file), text.replaceAll('__VERSION__', version));
	}
}

/** Returns the crates of crates.io compiled into the game, without build tools and macros, as cargo describes them. */
function shippedCrates() {
	// `cargo tree` for the exact features of this build, `cargo metadata` for
	// where each crate is on the disk.
	const tree = run('cargo', [
		...['tree', '--locked', '--package', 'sigilfall-web', '--target', target],
		...['--edges', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}'],
	]);
	const shipped = new Set(
		[...tree.matchAll(/^(\S+) v(\S+)/gm)].map(([, name, version]) => `${name} ${version}`),
	);
	const { packages } = JSON.parse(
		run('cargo', ['metadata', '--locked', '--format-version', '1', '--filter-platform', target]),
	);
	return packages
		.filter((crate) => crate.source && shipped.has(`${crate.name} ${crate.version}`))
		.sort((a, b) => a.name.localeCompare(b.name));
}

/** The text of the MIT License for a crate published without it, with the authors it declares. */
function mitText(crate) {
	const holders = crate.authors.join(', ') || `the ${crate.name} authors`;
	const notice = readFileSync(join(rootDir, 'LICENSE-MIT'), 'utf8');
	return notice.replace(/^Copyright.*$/m, `Copyright (c) ${holders}`);
}

/**
 * Returns the licence texts that cover a crate: the MIT one when the crate
 * leaves the choice, else every one it carries.
 */
function licenceTexts(crate) {
	const folder = dirname(crate.manifest_path);
	const files = readdirSync(folder).filter(
		(file) => /^(licen[cs]e|copying|notice|unlicense)/i.test(file) && statSync(join(folder, file)).isFile(),
	);
	const texts = files.map((file) => readFileSync(join(folder, file), 'utf8').replaceAll('\r\n', '\n').trim());
	const expression = crate.license ?? '';
	const allowsMit = /\bMIT\b/.test(expression) && !/\bAND\b/.test(expression);
	const mit = texts.filter((text) => /Permission is hereby granted, free of charge/.test(text));
	if (allowsMit) return mit.length > 0 ? mit : [mitText(crate).trim()];
	if (texts.length === 0) {
		throw new Error(`${crate.name} ${crate.version} (${expression}) comes without a licence text: add it here.`);
	}
	return texts;
}

/** Writes `licenses.txt`: the notices the licences of the crates ask for, each text once with the crates it covers. */
function writeLicences() {
	const crates = shippedCrates();
	const covered = new Map();
	for (const crate of crates) {
		for (const text of licenceTexts(crate)) {
			covered.set(text, [...(covered.get(text) ?? []), crate]);
		}
	}
	const rule = '='.repeat(80);
	const sections = [...covered].map(([text, users]) => {
		const list = users.map((crate) => {
			const source = crate.repository ? ` (${crate.repository})` : '';
			return `- ${crate.name} ${crate.version}, ${crate.license}${source}`;
		});
		return `${rule}\nUsed by:\n${list.join('\n')}\n${'-'.repeat(80)}\n${text}\n`;
	});
	const own = ['LICENSE-MIT', 'LICENSE-APACHE'].map((file) => readFileSync(join(rootDir, file), 'utf8').trim());
	const introduction = `LICENSES OF SIGILFALL IN THE BROWSER

Sigilfall is distributed under the MIT or Apache-2.0 license, both below. The
game this page runs includes ${crates.length} open source crates, listed after them with
their license texts; the source code of each is available on
https://crates.io.
`;
	const parts = [introduction, ...own.map((text) => `${rule}\nSigilfall\n${'-'.repeat(80)}\n${text}\n`), ...sections];
	writeFileSync(join(outputDir, 'licenses.txt'), parts.join('\n').replaceAll('\r\n', '\n'));
	return crates.length;
}

checkWasmBindgen();
rmSync(outputDir, { recursive: true, force: true });
mkdirSync(outputDir, { recursive: true });
compile();
writePage();
const crateCount = writeLicences();
const size = statSync(join(outputDir, 'sigilfall_bg.wasm')).size;
console.log(`site/public/web: the game (${(size / 1024 / 1024).toFixed(2)} MiB) and the licences of ${crateCount} crates`);
