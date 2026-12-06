import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';
import pkg from './package.json' with { type: 'json' };

// The version the app shows (Help > About). CI sets SAGA_SCRIBE_BUILD_VERSION
// for nightlies (nightly-<commit>); other builds are v<package version>
const appVersion = process.env.SAGA_SCRIBE_BUILD_VERSION?.trim() || `v${pkg.version}`;

export default defineConfig({
	define: {
		__APP_VERSION__: JSON.stringify(appVersion)
	},
	plugins: [
		sveltekit({
			preprocess: vitePreprocess(),
			adapter: adapter({
				fallback: 'index.html'
			}),
			// Keep the project-wide `$lib/` import convention (SvelteKit 3 dropped the built-in alias)
			alias: {
				$lib: 'src/lib'
			}
		}),
		tailwindcss()
	],
	server: {
		watch: {
			// Build output, not sources: the Rust target directory, and local
			// Flatpak builds (a whole sandbox filesystem, with symlink loops)
			ignored: ['**/src-tauri/target/**', '**/flatpak-build/**', '**/flatpak-repo/**']
		}
	},
	resolve: {
		dedupe: [
			'@codemirror/state',
			'@codemirror/view',
			'@codemirror/language',
			'@codemirror/commands',
			'@codemirror/search',
			'@codemirror/lint',
			'@codemirror/lang-xml'
		]
	}
});
