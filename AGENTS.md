# Agent Instructions for Saga-Scribe

## 0. Hard Rule: Hands Off the Flatpak Packaging

**No AI agent may modify anything in `flatpak/`**: the manifest (`app.sagascribe.Sagascribe.yml`), the AppStream metainfo (`app.sagascribe.Sagascribe.metainfo.xml`), the `.desktop` file, the wrapper script and `build-flatpak.sh`. Not to create, edit, reformat, move or delete a file there, not even a comment or a release note, and not when another instruction in this file seems to call for it. Flathub's policy on AI-generated submissions doesn't say exactly which files it covers, so all the Flatpak packaging stays human-written.

When a change needs something in `flatpak/` updated (a new runtime or SDK extension, a new bundled resource directory, a new permission in `finish-args`, a changed build step, a release entry or feature summary in the metainfo), make the rest of the change, then tell the maintainer exactly what is needed and add it to `TODO.md` if it isn't done in the same session. Don't draft the wording for them to paste in. Reading these files and running `flatpak/build-flatpak.sh` are fine. Human contributors are not bound by this rule.

## 1. Build, Lint, and Test Commands

**Development environment:** run every build, test and check inside the Nix development shell from `flake.nix`: `nix develop` for an interactive shell, or `nix develop -c <command>` for a single command (e.g. `nix develop -c bun run check:all`, `nix develop -c bash -c "cd src-tauri; cargo test"`). It provides bun, the Rust toolchain pinned in `rust-toolchain.toml` and the system libraries (libxml2, WebKitGTK, …), so results don't depend on what the host has installed. Flakes must be enabled (`experimental-features = nix-command flakes` in `nix.conf`). Use the host's toolchain only if Nix isn't available, and say so.

**Package Manager:** Always use `bun`.

### Frontend (Svelte/TypeScript)
- **Install:** `bun install`
- **Dev Server:** `bun run dev`
- **Build:** `bun run build`
- **Type Check:** `bun run check` (Svelte-check)
- **Lint:** `bun run check` covers most linting needs.
- **Test:** `bun run test:js` (Vitest, jsdom; `*.test.ts` next to the module under test). Components can be mounted with Svelte's `mount`/`flushSync`; name such tests `*.svelte.test.ts` so runes like `$state` work in them (see `XsltRenderer.svelte.test.ts`). Effects that write state must not read it back (`untrack`), or Svelte aborts with `effect_update_depth_exceeded`, which SvelteKit shows as a 500 error page. Shared fixtures live in `src/lib/rendered/fixtures.ts`. `HOLMPERG=1 bun run test:js` also runs the slow full-manuscript equivalence test.
- **All tests:** `bun run test` (frontend + Rust)

### Backend (Rust)
*Note: Run these commands inside `src-tauri/` or use the provided wrapper scripts.*

- **Lint (Clippy):** `cd src-tauri; cargo clippy -- -D warnings` (or `bun run check:rust`)
- **Test (All):** `cd src-tauri; cargo test` (or `bun run test:rust`)
- **Test (Single):** `cd src-tauri; cargo test -- test_name_here`
  - *Critical:* When running cargo commands via the Bash tool, avoid `cd src-tauri && cargo ...`. Use `cd src-tauri; cargo ...` or `bash -c "cd src-tauri && cargo ..."` to avoid exit code 127 errors.

### Full Check (Required Before PRs)
- **Verify everything:** `bun run check:all` (runs `check:versions`, `svelte-check` and `cargo clippy`)
- **Always use this command** before committing or creating PRs. Both frontend and Rust clippy checks must pass for merging.

### Versioning (SemVer)
The project follows [Semantic Versioning](https://semver.org/); while in 0.x, a **minor** bump (0.5 → 0.6) covers new features and breaking changes, a **patch** bump (0.6.0 → 0.6.1) covers fixes only.
- **One version everywhere:** `package.json`, `src-tauri/Cargo.toml` (then `cargo update -p saga-scribe` for `Cargo.lock`), `src-tauri/tauri.conf.json`, the status line in `README.md` ("version X.Y.Z") and the newest heading in `CHANGELOG.md` (`## [X.Y.Z] - Unreleased` until release). `bun run check:versions` (`scripts/check-versions.ts`, part of `check:all`, run on every PR) checks all of these, plus the Flatpak metainfo (maintained by humans, see section 0) and `SECURITY.md` below. When a bump adds a new place the version is written, add it to the script.
- **Bump on the first change after a release:** once `vX.Y.Z` is tagged, the next commit that isn't purely a fix bumps the minor version; a fixes-only follow-up bumps the patch. Check `git tag` / `gh release list` before starting work.
- **Branch names follow the target version:** work towards 0.6.0 happens on `dev/0.6.0` (or `dev/0.6.0-<topic>`).
- **Third-party licences:** after adding, removing or upgrading dependencies, run `bun run licenses` to regenerate the tables in `THIRD_PARTY_LICENSES.md`; describe new bundled fonts or data there by hand.
- **Changelog:** record user-visible changes under the unreleased version in `CHANGELOG.md` (Keep a Changelog format) as they land.
- **At release time**, in the same commit:
  - set the release date in `CHANGELOG.md` (`## [X.Y.Z] - YYYY-MM-DD`);
  - a human adds a `<release version="X.Y.Z" date="YYYY-MM-DD">` entry, with the same date and a short plain-language summary, at the top of `<releases>` in `flatpak/app.sagascribe.Sagascribe.metainfo.xml` (Flatpak and software centres show the version and notes from there; the manifest has no version). Agents don't (section 0): an agent preparing a release does the other steps and leaves this one to the maintainer. Once the changelog is dated, `check:versions` fails until the entry exists. That is expected, and it must not be "fixed" from the agent side;
  - on a minor release, move the supported version in `SECURITY.md` to `X.Y.x`.
  The release workflow refuses to publish unless `check-versions.ts --release vX.Y.Z` passes.
- **Project file format** (`.teis`, see `src-tauri/src/commands/file.rs`) is versioned separately (`FORMAT_VERSION`; 2.1 since 0.8.0, older formats are refused); bump it whenever the archive contents change, and from 0.8.0 on keep older versions loadable.

### Documentation
Docs drift silently, so update them in the same change as the code:
- **`docs/user-guide.md`:** whenever something users see or do changes (a dialog, a button's place or label, a shortcut, a menu, an export, a setting, shorthand syntax). Name UI elements by their labels in the app. It is written for textual scholars: plain, neutral prose, no marketing.
- **`README.md`:** when a feature it describes, the install files, or the build prerequisites change (CI's `apt-get`/`brew` lines are the source of truth for the latter). Same tone as the user guide.
- **`CONTRIBUTING.md`:** when the project layout or the contributor workflow changes; it points here for conventions rather than repeating them.
- **`SECURITY.md`:** when a protection it lists changes (sanitizing, parsing, CSP, file writing), and the supported version (see Versioning).
- **`docs/UI_STANDARDS.md`:** when UI conventions or libraries change; update its "Verified" date when you check it.
- **`flatpak/…metainfo.xml` `<description>`:** needs updating when the feature summary changes, but only humans edit it (section 0). Agents tell the maintainer instead.
- **Help dialog** (`src/lib/components/HelpDialog.svelte`): its shortcut and syntax lists must match the keymaps and the shorthand, like the user guide.
- When touching a doc, check it against the code rather than only appending to it; remove what no longer exists.
- **`TODO.md`:** known bugs and planned work without a version yet. Add to it when you find a problem you don't fix in the current change; remove entries when they are done.

## 2. Code Style Guidelines

### General
- **Conventions:** Adhere strictly to existing conventions. Analyze surrounding code first.
- **Dependencies:** Keep external dependencies to an absolute minimum.
- **Security:** Never roll your own auth or crypto.

### Frontend (Svelte 5 + TypeScript)
- **Framework:** Svelte 5. Use Runes syntax (`$props`, `$state`, `$derived`) extensively.
- **Components:** Use `lang="ts"`. Define props with `let { prop }: { prop: Type } = $props();`.
- **Imports:** Use `$lib/` alias for local imports.
- **Formatting:** 4 spaces indentation.
- **Naming:** PascalCase for components (`Editor.svelte`), camelCase for functions/vars.
- **Visual Style:** Refer to docs/UI_STANDARDS.md for our UI masterdoc. Style every new component as described.
- **Accessibility (a11y):** All components MUST pass Svelte's a11y checks (`bun run check` must show 0 warnings). This is not optional.
  - Use semantic HTML elements (`<button>`, `<nav>`, `<main>`, etc.)
  - All form inputs must have associated labels (use `for`/`id` or wrap in `<label>`)
  - For control groups, use `role="group"` with `aria-labelledby`
  - Interactive elements must be keyboard accessible
  - Images need `alt` attributes
  - Exception: Modal backdrop click-to-dismiss does not require keyboard equivalent

### Backend (Rust)
- **Style:** Standard Rust idioms (`rustfmt`). 4 spaces indentation.
- **Comments:** Doc comments (`///`) for public items.
- **Error Handling:** Use `Result` and `Option`. Propagate errors, avoid `unwrap()`/`expect()` in production code.
- **Modules:** Keep structure clean. New parser logic goes in `src/parser/`.

---

# Project Documentation

## Overview
Saga-Scribe is a Tauri desktop application for manuscript transcription using a custom DSL that compiles to TEI-XML, with MENOTA support.

**The XML is the source of truth; everything else is a view.** The TEI-XML file is the end product and must be complete: every edit (shorthand, word panel, metadata editor, annotations) is written into the document's XML tree, and nothing a view doesn't show may be lost or kept only on the side. A view reads the XML and writes its changes back into it; it never rebuilds the XML from its own state. New code that keeps edition data outside the XML, or regenerates the XML from the shorthand, breaks this (see `docs/DOCUMENT_MODEL.md`). New documents are trees too: their first compile makes the file from the template and the shorthand (the native compile, `NativeSession`, runs once) and stages it like an import (`create_document` in `commands/import.rs`, `createFromTemplate` in `+page.svelte`); every later compile is the imported path.

**Stack:** Svelte 5 + SvelteKit (Frontend), Rust + Tauri 2.9 (Backend).

## Architecture
```
saga-scribe/
├── src/                          # Frontend
│   ├── lib/
│   │   ├── components/           # UI Components
│   │   ├── parser/               # DSL syntax highlighting (Lezer)
│   │   ├── stores/               # Svelte stores (Runes/Svelte 5)
│   │   └── tauri.ts              # IPC Bridge
│   └── routes/+page.svelte       # Main Entry
├── src-tauri/                    # Backend
│   ├── src/
│   │   ├── parser/               # DSL Compiler (Lexer, AST, Tokenizer)
│   │   ├── commands/             # Tauri Commands
│   │   ├── template/             # Template Manager
│   │   ├── normalizer/           # MENOTA Normalization
│   │   └── entities/             # Entity Registry
│   └── tauri.conf.json
└── static/                       # Assets (Fonts, JSON dictionaries)
```

## Key Files
- **Document tree:** `src-tauri/src/document/` (libxml2's parse copied into an arena with byte spans; the writer copies unchanged nodes from the original text; `write_checked` also checks that the output reads as the same tree, which compiles skip for speed). `project.rs` turns the body into the importer's segments and their shorthand (`importer/tei/extraction.rs` has `segments_to_dsl`). Nodes are kept small (a test guards their size): a long saga has millions. See `docs/DOCUMENT_MODEL.md`. `profile.rs` reads how a file encodes its transcription (levels, `<choice>`, abbreviations, punctuation, lineations); the compiler and importer ask it instead of assuming MENOTA's three levels (`CompilerConfig::levels`)
- **Imported session:** `ImportedSession` in `src-tauri/src/commands/parse.rs` holds the imported document: importing or opening a project stages it, the frontend loads it by a handle (`set_imported_document`), and saving writes the file as it now is (`document.xml`, `.teis` 2.0) with its profile and the records still open (`ImportedSource::open_records`, found again by place and fingerprint, `document/anchor.rs`). The frontend never holds the document. The session reads words in the file's tree (`patching::Originals`); its segments don't keep copies of the XML
- **DSL Parser:** `src-tauri/src/parser/syntax.rs` (parsing), `src-tauri/src/parser/compiler.rs`
- **Editor highlighting:** `src/lib/parser/tei-dsl.grammar`, whose tokens come from `src/lib/parser/tokens.ts`: a rule-for-rule copy of `syntax.rs`'s scanning. Change both together (run `bun run build:grammar` after editing the grammar); the corpus test catches drift
- **Word Tokenizer:** `src-tauri/src/parser/wordtokenizer.rs`
- **Entities:** `static/entities/menota.json`, `src-tauri/src/entities/registry.rs`
- **Editor:** `src/lib/components/Editor.svelte`
- **ONP Dictionary:** `src-tauri/src/dictionary/onp.rs`

## DSL Syntax Reference (Brief)
| Syntax | Output | Description |
|--------|--------|-------------|
| `//` | `<lb/>` | Line break |
| `//n` | `<lb n="n"/>` | Numbered line break |
| `///n` | `<pb n="n"/>` | Page break |
| `//{n}`, `///{n}` | `<lb n="n"/>` | Any break number (letters, spaces) |
| `.p` | `</p><p>` | New paragraph (standalone token; `¶` itself is the MENOTA character `:para:`) |
| `{m=e}` | `<am>m</am>` (facs), `<ex>e</ex>` (dipl), `e` (norm) | Abbreviation mark and expansion, inside a word or a whole word (`{kgs=konungs}`); the mark is shorthand (`{f?{:rabar:}?=fra}`), a text `=` in it `\=`; a fused letter's base letter (`{:kbar:=konun}` → `k<ex>onun</ex>`) comes from `entities::base_letter` (MUFI's list); `{=e}` has no mark |
| `{m}` | as `{m=e}` with the store's default `e` | Abbreviation store: `importer/tei/abbreviations.rs` (inferred on import, `abbreviations.json` in the project, `src/lib/stores/abbreviations.ts`; the editor sends its defaults with every compile) |
| `[...]` | `<gap/>` | Gap |
| `[...<txt>]` | `<gap/><supplied>txt</supplied>` | Gap + Supplied |
| `<txt>` | `<supplied>txt</supplied>` | Supplied (content is DSL: entities, breaks, abbreviations) |
| `<a b>`, `< a>` | `<supplied><w>a</w> <w>b</w></supplied>` | Supplied around words (whitespace in it, not glued: markup `supplied` with opener `<`) |
| `-{txt}-` | `<del>txt</del>` | Deletion (content is DSL, as in `<txt>`) |
| `+{txt}+` | `<add>txt</add>` | Addition (content is DSL) |
| `?{txt}?` | `<unclear>txt</unclear>` | Unclear reading (content is DSL) |
| `:name:` | `&name;` | Entity |
| `#.x.#` | `<num>.x.</num>` | Numeral (a token of its own, not a word) |
| `\c` | `c` | The character `c` as text, part of the word (`ꝼæ\;ðꝛ`); after punctuation it continues it (`,\,`) |
| `.name{dsl}` | `<name>…</name>` | Any element; between words it goes around them (`Node::Open`/`Close`, each word still a token), attached to letters it is inside the word (`Node::Inline`). Short forms: `*{}*` hi, `&{}` seg, `${}` surplus, `.psname`/`.fname`/`.plname`, pairs `.corr{sic=corr}` and `.trans{orig=reg}`, `.rdg[wit]{}` |
| `.space[n]`, `.hs{h}`, `///c=B` | `<space quantity/>`, `<handShift new/>`, `<cb n/>` | The importer writes `<cb>` and `<handShift>` (`Segment::ColumnBreak`/`HandShift`); `<space>` inside words isn't shown yet |

## Testing
- Rust: `cd src-tauri; cargo test` (~280 tests: parser, compiler, importer round-trip, normalizer, dictionary, the document tree)
- Menota corpus (opt-in): `scripts/fetch-menota-corpus.sh` downloads the whole Menota catalogue (texts and charters) into `tests/corpus/menota` (not committed); `cd src-tauri; MENOTA_CORPUS=../tests/corpus/menota cargo test --release corpus_ -- --test-threads=1 --nocapture` runs the corpus gates of `docs/DOCUMENT_MODEL.md` (a few minutes; one at a time, as each loads the whole corpus). Run it when changing how XML is read or written
- Frontend: `bun run test:js` (rendered-text parsing, incremental rendering equivalence, XSLT sanitizing, text diff, highlighting grammar against the shared DSL corpus)
- DSL corpus: `tests/fixtures/dsl-corpus.json` holds DSL inputs with the constructs the Rust parser finds; the editor's grammar must find the same (`src/lib/parser/corpus.test.ts`). After changing the DSL syntax or adding cases, regenerate it with `cd src-tauri; UPDATE_DSL_CORPUS=1 cargo test corpus` and review the diff
- Note: jsdom has no `XSLTProcessor`; XSLT transforms themselves are not covered by unit tests.

## Fonts
Uses **Junicode** (in `static/fonts/`) for MUFI characters.

## Imported Mode (Round-Trip) Guarantees
The user's file is privileged. Reading it must never change it:
- Unedited content is emitted byte-for-byte: the patcher (`patching.rs`) turns the edited DSL into operations on segments, which are applied to the file's tree (`importer/tei/apply.rs`, step 3b of `docs/DOCUMENT_MODEL.md`); the tree's writer copies every node an edit didn't touch from the original text (`document/write.rs`). Copies of the tree share the nodes they don't change, so an edit costs what it touches. Gate: `corpus_edits_are_put_back_locally` (PutGet and Locality).
- Whitespace-only or otherwise non-semantic DSL changes must produce no XML change.
- An edited word is merged into its XML, not written anew (`src-tauri/src/document/merge.rs`): markup the DSL doesn't show moves with the text, a level the edit can't be placed in is kept, and a level the word doesn't have is never added. Gate: `corpus_edited_words_keep_their_markup`.
- Invalid DSL is an error, never an empty document; save/export refuse to write a failed compile.
- Annotations other than lemmas are written into their words each compile, as the compiler writes them for new documents (`write_annotations` in `commands/parse.rs`, `with_annotation_markup` in `document/merge.rs`): the exported XML, which is also the project's, is the edition. A word without annotations stays byte-identical.
- Confirmed lemmas are written into the words' start tags (`write_lemmas_placed`), but only where they differ from what the tag says with references resolved: lemmas loaded from the file must leave it byte-identical (`test_menota_file_with_its_own_lemmas_stays_byte_identical`).
- The XML and the DSL generated from it read as the same tokens, one to one (`test_menota_file_xml_and_dsl_read_as_the_same_tokens`, corpus gate `corpus_xml_and_shorthand_read_as_the_same_tokens` on all 288 Menota files); DSL → XML → DSL likewise. Neighbours with nothing between them in the XML are set apart (a note by a space, others by `|`), characters that would split a token are escaped (`\;`), a `<num>` is `#…#`, break numbers the plain form can't hold are in braces and supplied text with markup in a word is `<…>` (`document/project.rs`, `segments_to_dsl`). A new XML construct the DSL can't express breaks this: give it DSL syntax rather than special-casing the patcher.
- Word numbers: lemmas and annotations are stored by word number (the n-th `<w>` of the body, as the previews count). The backend tracks which token is which across edits in both modes (`src-tauri/src/identity.rs`; `Tracked`, the compiler's word keys), and each compile returns `renumbering`: where the previous compile's words went. `src/lib/stores/compileSession.ts` runs compiles one at a time, applies the renumbering (`onRenumbering`) and only then lets the next compile gather its payload: annotations sent to the backend are always numbered by its previous compile. A compile without guidance means a new document (no renumbering). Anything new that stores word numbers must be renumbered in `onRenumbering`.
- Word identity: the backend `Patcher` (`patching.rs`) remembers each token of the last compiled DSL and which original word it is. The editor's changes since then (`src/lib/editor/editHistory.ts`, sent as `Guidance`) let untouched words keep their identity outright; only edited ranges are matched by comparison. Guidance only refines which word is which: without it (or out of step) the patcher compares whole documents, and the output must be correct either way (`test_guided_character_edits_always_reimport_as_edited` fuzzes this).
- Parse TEI documents with `crate::xml::parse` (`src-tauri/src/xml.rs`), never libxml2 directly: it declares the document's entities first (libxml2 2.9 drops undeclared ones, 2.14+ keeps them) and disables network access. CI tests on Ubuntu's libxml2 2.9 while local machines usually have 2.14+, so entity handling bugs may show up in only one of them.
- Markup around tokens (`markup_of` in `document/project.rs`): its tags are `Structural` segments with `shown` (`.q{`, `}`, a pair's `=`), tokens of their own. In `apply.rs` an added start and end wrap what is between them (`absorb`), a removed start unwraps, a changed start renames; ends are alike and close the innermost open markup; kept markup open in the shorthand takes in what follows (`absorb` over `open`), and one that ends earlier puts the rest out after it (`close`). Pairs: `pair_halves`, the `=` ends the first half. Crossing other elements is refused (`check_markup_edits`, `MARKUP_DOESNT_FIT`). Attributes set on markup typed since opening are kept by token (`TreeSource::token_attributes`). Markup holding a `<p>` stays hidden.
- Changing how imported XML is written as DSL needs no version or conversion: opening a project imports its saved file (`document.xml`) again and keeps the stored shorthand only where it reads as that projection (`keep_as_written` in `importer/tei/patching.rs`, called from `stage_project` in `commands/file.rs`); elsewhere the projection wins and the log says how many places changed. Projects in `.teis` formats before 2.1 are refused (`check_format`).
- Regression tests: `test_menota_file_unchanged_is_byte_identical` and friends in `src-tauri/src/importer/tests.rs`.

## Development Notes
- **Toolchain:** Rust is pinned in `rust-toolchain.toml` (CI reads it too, via `.github/actions/setup-rust`); the crate MSRV is `rust-version` in `src-tauri/Cargo.toml`.
- **Nix:** `flake.nix` provides the development environment (`nix develop`, the default for all commands, see section 1), reading the Rust toolchain from `rust-toolchain.toml`. When a build prerequisite changes (CI's `apt-get`/`brew` lines), update the flake too, and check that `nix develop -c bun run check:all` still works.
- **CI:** PRs to `main` run `test.yml`; pushes to `main` run the full multi-platform `build.yml`. The nightly release is `nightly.yml`: every night it builds the newest `dev/X.Y.Z` branch (skipping one already tagged `vX.Y.Z` or unchanged since the last nightly) through `build.yml`, into a new draft that replaces the previous nightly (and moves the `nightly` tag to the built commit) only once every platform succeeded. A nightly names itself `nightly-<commit>` (Help > About, the perf log): the build sets `SAGA_SCRIBE_BUILD_VERSION`, read by `vite.config.ts` (`__APP_VERSION__`, `src/lib/version.ts`) and `src-tauri/src/perf.rs`; other builds show `v` and the package version. Installer versions stay the package version, and the Flatpak's metainfo lists only releases. Run it manually to publish a nightly now, optionally of another branch (`gh workflow run nightly.yml -f branch=<branch>`). Dev branches don't build automatically: to check every platform before merging, run "Build" manually on the branch (`gh workflow run build.yml --ref <branch>`), which builds without publishing. Windows libxml2 setup lives in `.github/actions/setup-libxml2-windows` (shared by build and release).
- **Flatpak:** the app is compiled inside the GNOME SDK (`flatpak/app.sagascribe.Sagascribe.yml`, with the Rust and LLVM SDK extensions), so it links the runtime's libraries; only the frontend is built outside (`bun run build`). Build locally with `flatpak/build-flatpak.sh`. Don't package a binary built on the host or Ubuntu: it links that system's libraries (e.g. `libxml2.so.2`, which GNOME runtimes no longer ship). Agents never edit anything in `flatpak/` (see section 0); moving to a new GNOME runtime is the maintainer's job. An agent asked to help may look up the new SDK's `org.freedesktop.Sdk.Extension` version (`flatpak info --show-location org.gnome.Sdk//N`, `metadata`) and the extensions available for it, and report what the manifest should say. The CI workflows' Flatpak container image (`gnome-N` in `build.yml`/`release.yml`) must match the manifest's runtime, so agents change it only together with the maintainer's manifest change.
- **SvelteKit 3:** configuration lives in `vite.config.ts` (`sveltekit({...})`); there is no `svelte.config.js`. The `$lib` alias is configured there.
- **PDF export:** the main window paginates the export HTML with Vivliostyle in an off-screen iframe (`src/lib/utils/paginate.ts`; hidden windows throttle timers, which makes Vivliostyle ~20x slower) and hands the static pages to the hidden `/print` window, which prints them with zero native margins. Page layout (margins, page numbers) lives in `withPrintStyles()` (`src/lib/utils/pdfExport.ts`). Vivliostyle is AGPL-3.0, compatible with our GPL-3.0-or-later.
- **XSLT preview by page:** stylesheets declaring `<?saga-scribe render="page"?>` (like `static/xsl/simple.xsl`) are applied one page at a time and only re-run on changed pages (`src/lib/rendered/xsltPages.ts`). Such a stylesheet's output for an element may only depend on the element and its ancestors: when editing `simple.xsl`, don't use `preceding::`/`following::`, keys or document-wide counts (pass document-wide facts as parameters instead, like `lineBased`), or remove the declaration.
- **XSLT output:** always pass through `sanitizeXsltHtml()` (`src/lib/utils/xslt.ts`, which also holds the shared preview/export pipeline) before rendering or exporting; the app runs under a strict CSP (`src-tauri/tauri.conf.json`).
- **Performance log:** start the app with `--perf-log` (or `--perf-log=<file>`; in development `SAGA_SCRIBE_PERF_LOG=1 bun run tauri dev`) to log how long each stage of the work behind an edit takes, from both sides, as JSON lines in the app's log directory (`src-tauri/src/perf.rs`, `src/lib/perf.ts`). Late frames are logged as `ui.stall`. When adding heavy work, time it there (`perf::timer()`, `perfTime`)
- **Cargo Command Quirk:** `cd src-tauri && cargo ...` fails. Use `cd src-tauri; cargo ...`.
- **Bun:** Always use `bun` instead of `npm`.

## Async Patterns (Critical for UI Responsiveness)

Large manuscripts can have 50k+ tokens. Any synchronous operation processing this much data will freeze the UI and block CSS animations. Follow these patterns:

### Frontend: Chunked Async Processing
For any operation that processes large data (parsing, rendering, transforming):
```typescript
// Helper to yield to browser for smooth animations
const yieldToMain = () => new Promise(resolve => setTimeout(resolve, 0));

// Yield every N items to keep UI responsive
async function processLargeData(items: Item[]) {
    const YIELD_EVERY = 500;
    for (let i = 0; i < items.length; i++) {
        if (i % YIELD_EVERY === 0) {
            await yieldToMain();
        }
        // Process item...
    }
}
```

### Typing comes first
A keystroke must show up in the editor at once, whatever the document's size: researchers who can't type fluently in the app transcribe elsewhere and paste. Work that redraws the previews waits for a pause in typing (`whenTypingPauses` in `src/lib/editor/typing.ts`; the preview pane does this for its views). Per-word work in the rendered text must be a lookup, never a scan of all annotations or lemmas (a lemmatized manuscript has tens of thousands). Check with the performance log: `ui.stall` entries while typing are bugs.

### Loading Spinners
Use SVG spinners with `<animateTransform>` instead of CSS animations - they're more reliable during heavy processing:
```svelte
<svg viewBox="0 0 50 50" width="48" height="48">
    <circle cx="25" cy="25" r="20" fill="none" stroke="currentColor"
        stroke-width="4" stroke-linecap="round"
        stroke-dasharray="90, 150" stroke-dashoffset="0" class="text-primary">
        <animateTransform attributeName="transform" type="rotate"
            from="0 25 25" to="360 25 25" dur="1s" repeatCount="indefinite"/>
    </circle>
</svg>
```

### Backend: Tauri Commands
All Tauri commands that do heavy work should:
1. Use `#[tauri::command(async)]`
2. Use `tauri::async_runtime::spawn_blocking()` for CPU-bound work

### Key Files with Async Patterns
- `src/lib/components/RenderedText.svelte` - Async XML parsing with `extractTokensAsync()`
- `src-tauri/src/commands/parse.rs` - Async compile with `spawn_blocking()`
- `src-tauri/src/commands/import.rs` - Async import with `spawn_blocking()`

## Feature status:

- [x] Search/replace functionality in editor
- [x] Editor undo/redo (CodeMirror has built-in support, needs UI integration)
- [x] Import from other transcription formats (TEI-XML, text)
- [x] XSLT support for rendering from XML (browser-based XSLTProcessor)
- [x] Text rendering performance (page-based chunking, removed 5k token limit)
- [x] Clean up README, docs to include new features
- [x] Collapsible sections in editor for long manuscripts (fold at page breaks)
- [x] Manuscript metadata editor (beyond template header)
- [x] Word- and character-level annotations beyond lemmatization
- [x] Export to additional formats (HTML, PDF)
- [x] Custom entity set management (add/remove entities beyond MENOTA)
- [x] Imported mode for round-trip TEI-XML editing with structure preservation
- [ ] Performance optimization
- [ ] Code cleanup, refactoring

