# To do

Known problems and planned work that isn't scheduled for a version yet. Remove an entry
when it is done (and record it in CHANGELOG.md if users notice).

## Interface

- (PENDING USER TESTING)**Accessibility review, remaining parts.** Done so far (dialog focus, tab keys, names,
  contrast) and the rules that follow are in "Accessibility" in
  `docs/UI_STANDARDS.md`; record new findings there too. Still to do:
  - keyboard: work through the main workflow in the running app with the keyboard alone,
    to confirm what code review and unit tests found (e.g. that focus lands well in each
    dialog and returns to the opener);
  - screen readers: try Orca (Linux), VoiceOver (macOS) and NVDA (Windows) on the main
    workflow (transcribe, open a word, lemmatize, export);
  - zoom and font size: the layout at 200% zoom and with the largest editor font (24 px).

## Document model

- **Document model** (`docs/DOCUMENT_MODEL.md`, design agreed 2026-11-11): the XML is the
  only truth, views are lenses, and a project profile describes the transcription levels.
  Done: steps 1 to 3 (the tree, the projection, edits merged into words and applied to the
  tree, replaced and moved words), step 4
  (the profile, confirmed on import; pinned normalized forms; one lineation for `//n`),
  step 6 (`.teis` 2.0: imported documents saved as `document.xml` with their profile, open
  records and annotation anchors; new documents keep words set in the XML tab), and the
  word panel's XML tab of step 5 (all 2026-11-21); step 5 is done as decided on
  2026-11-22 (attributes and levels have controls, the markup tab sets attributes, the
  rest is edited in the XML tab), and a word typed in the shorthand gets its XML set
  right away (2026-12-05).
  Corpus gates: `scripts/fetch-menota-corpus.sh`, then
  `cd src-tauri; MENOTA_CORPUS=../tests/corpus/menota cargo test --release corpus_ -- --test-threads=1`
  (run them one at a time; together they can run out of memory).
- **Text outside words in documents without `<w>`** is still split at punctuation by the
  shorthand (`Hello,` is one segment, two tokens); in documents with `<w>` such loose text
  is escaped like a word.
- **Without the editor's guidance, the patcher can move tokens.** Comparing whole
  documents, it may pair a run of identical tokens (e.g. `[...5]`) differently, delete
  them and insert them again as new ones, which loses their markup. The app always sends
  guidance, but the patcher falls back to comparing when guidance doesn't fit: with the
  last compile's shorthand (since 2026-12-05; before the first compile, with the file as
  opened), so only the tokens changed since then can be mixed up. Words
  deleted and inserted again with the same text are recognised as moved
  (`Patcher::recognise_moves`) when it is clear which is which (as many deleted as
  inserted, or the guidance says); gaps, punctuation and breaks aren't, and neither is a
  moved word that is also edited before the next compile.
- **A session's tree is large**: about 240 MB for Njáls saga (16 MB, 1.8M nodes) at 112
  bytes a node (was 200), plus each text node's own string and each element's list of
  children. Text could be read from the file's text where it has no references.
- **Compiles don't check their output**: exporting TEI-XML refuses XML libxml2 doesn't
  read as well-formed (`export_tei`), and saving a project warns when its `output.xml`
  isn't, but a compile writes with `Tree::write_recording`, unchecked (`write_checked`,
  which parses the whole file again, is too slow for every edit and is used by tests
  only), so nothing checks that the written file reads as the tree it came from. The tree check could run on the nodes an edit wrote anew.
- **After the document model works:** inferring a changed lemma and analysis after an
  edit (and from them dipl and norm), which needs a robust lemmatizer.

## Shorthand (DSL)

- **Design pass for legibility.** Frequent constructs should be short, and `.tag{…}`
  should remain only for rare ones. Breaking changes are acceptable. Frequency varies a lot
  between manuscripts and editors (e.g. supplied text), so counts across a corpus inform
  the design but don't rank editorial constructs by importance.

  **Survey (2026-11-09)** of the whole Menota catalogue: 91 texts (2.5M words) and 196
  charters (`https://clarino.uib.no/korpuskel-api/download-zip?corpus=menota`, and
  `corpus=menota-diploma`; the catalogue's "Download all XML files"). Counts per 1,000
  words of generated DSL, per file (median / 90th percentile / max), for the texts:
  entities 556 / 821 / 1383; `.abbr[]{}` 174 / 437 / 462; `.norm{}` 46 / 88 / 130 (almost
  all punctuation found only on the normalized level, `.norm{,}` and `.norm{.}`); `~` line-end
  continuation 17 / 29 / 63 and compound join 8 / 20 / 39; `.p` 4 / 21 / 50; gaps 2 / 91 /
  322; notes 1 / 21 / 108; unclear 2 / 24 / 139. The rest depends even more on the
  manuscript and the editor; per-file tables and the generated DSL are easy to regenerate
  from the archive. Charters are mostly dipl-only (136 of 196), with few `.abbr` but 15,760
  `<ex>`. Findings for the design:
  - Entities are most of the markup (in facs-level files, 3–7 times as many characters as
    the text itself): showing them as glyphs is the biggest gain in legibility.
  - `.norm{,}`/`.norm{.}` is frequent and has no short form in the plan yet.
  - Abbreviations come in more shapes than `.abbr` shows: no `<am>` on the facs level
    (`<me:facs>&hstrok;</me:facs>` with `<me:dipl>h<ex>ann</ex></me:dipl>`, which the
    fused-letter rule must import), `<am>` without `<ex>` (Holm A 49, facs only), and
    `<ex>` without `<am>` (dipl-only files).
  - **Markup the DSL can't show is lost when a word is edited** (not yet fixed; it needs
    the new syntax, per "give it DSL syntax rather than special-casing the patcher"):
    - `<ex>` in dipl-only files: `hæn<ex>n</ex>aR` reads `hænnaR` in the DSL, and after an
      edit the word is `<w>hænnaRR</w>`, without its `<ex>` and its `<me:dipl>`. Needs an
      expansion without a mark, e.g. `hæn{=n}aR`. 535k `<ex>` in the texts' XML against
      300k `.abbr` in their DSL.
    - `<supplied>` inside a level: of 11,764 `<supplied>` in the texts, about 2,200 appear
      in the DSL. AM 242 fol, an initial left for the rubricator: facs `<gap extent="1"
      unit="initial"/>erollꝺin`, dipl `<supplied …>V</supplied>erollꝺin`. After an edit, the
      supplied `V` is gone, the gap became `<gap reason="illegible"/>`, and the word got a
      `<me:norm>` level the file doesn't have. Restorations spread over several words and
      lines (`rendition="first|middle|last"`, NRA fragments) need the same.

  Planned so far:
  - **Abbreviations as `{mark=expansion}`, with a store** (decided). Done (2026-11-22):
    the notation is parsed and compiled as the MENOTA handbook (ch. 6) encodes it, `<am>`
    on facs, `<ex>` on dipl, the word on norm; a fused letter's base letter comes from
    MUFI's character list (`static/characters/mufi-export.json`, `entities::base_letter`);
    `{=n}` has no mark; `.abbr[…]{…}` was removed (2026-12-05: a whole word is
    `{kgs=konungs}`, a mark may hold markup, `{f?{:rabar:}?=fra}`). Left:
    - (done 2026-11-22: the importer writes `<am>`/`<ex>` as `{…=…}` in the facsimile
      text, DSL rules 7 and 9; 2026-11-29, DSL rules 16: words whose marks and expansions
      don't pair up letter for letter, with punctuation, spaces or gaps, `<abbr>`/`<expan>`
      or swapped `<am>`/`<ex>` are `{…=…}` too; 2026-12-05: the last 5, a mark with markup
      inside it, `{f?{:rabar:}?=fra}`) left: in documents without `<w>`, `<am>`/`<ex>` in
      the loose text are read as text, so `word <am>þ</am><ex>at</ex>` reads `þ|þat`, not
      `{þ=þat}` (new documents always have `<w>`);
    - (done 2026-11-22: the store, `{mark}`, import filling it and writing short forms,
      DSL rules 8; the **Abbreviations** dialog, 2026-11-22) JSON export/import of a store
      for reuse;
    - (done 2026-11-22: in files whose profile says `<choice><abbr><expan>`, words
      without levels get that; `<me:punct>` files get their punctuation element)
  - **Supplied text with markup.** `<…>` and `[...3<ab>]` take shorthand content (done,
    DSL rules 4); supplied text over several words is `<…>` with whitespace in it
    (2026-12-05, `.supplied{…}` retired).
  - **Shorthand for the markup it doesn't show yet** (survey 2026-11-22: every element
    and attribute in the bodies of the Menota corpus that the shorthand hides, with
    counts, in `docs/shorthand-coverage.csv`, regenerated by `MARKUP_SURVEY=<file>` with
    the corpus test `corpus_zz_markup_survey`; proposals by the maintainer, 2026-11-22).
    The aim is at least every element the MENOTA handbook recommends. Done (2026-11-22):
    parsing and compiling all of the forms below (new documents), the editor's
    highlighting, the help dialog and the user guide. Left:
    - (done 2026-11-22, DSL rules 10: markup around tokens is shown on import, its tags
      `Structural` segments with `shown`; wrapping, unwrapping and renaming are applied
      to the tree, `apply.rs`)
      moving where kept markup ends and adding, renaming and removing pairs work too
      (2026-11-27; `<cb>` and `<handShift>` are shown
      since DSL rules 11, 2026-11-27; `<cb>` inside a word since 11, `<handShift>` inside
      a word since 16, 2026-11-29). Corpus survey
      of where each sits (2026-11-22): around tokens `<s>` 8,419, `<seg>` 8,446, `<q>`
      5,592, `<name>` 4,981, `<rdg>` 4,505, `<persName>` 754, `<hi>` 3,201, `<surplus>`
      319; inside a word's levels `<c>` 9,180, `<hi>` 7,408, `<sic>`/`<corr>` 1,462/1,196
      (mostly in a `<choice>` there), `<seg>` 908, `<cb>` 771, `<space>` 64, `<subst>` 48;
      between tokens `<cb>` 2,676, `<handShift>` 85;
    - (done 2026-11-22/27: markup inside a word is shown, from the level the shorthand
      follows; over a whole word too, `*{ok}*`, DSL rules 13; the import dialog doesn't
      count it as unsupported; 2026-12-05: typed, it goes on the levels the file has it
      on, `Profile::inline_levels`, and on the shown level) markup inside a word only on
      levels the shorthand doesn't show (a `<sic>`/`<corr>` on dipl only) isn't shown;
    - (done 2026-11-26/27: the word panel's **Markup** tab,
      `TreeSource::word_elements` / `set_element_attributes`; new documents are trees
      too, `create_document`; markup typed since the file was opened keeps its
      attributes by its token, `TreeSource::token_attributes`, 2026-11-27) they are
      lost if a compile can't follow which token is which (no editor guidance), until
      saved;
    - (done 2026-11-27: auto line numbers and pages as paragraphs are edits of the
      tree, `Profile::auto_line_numbers` / `pages_as_paragraphs`) the shorthand shows
      a typed `//` as typed until the project is opened again (then `//3`).
    - **Attributes are set by clicking, not typed.** Every element with attributes
      becomes clickable in the rendered text, like words, and opens in the word panel
      (the window's secondary part), whose controls set its attributes. This covers the
      most frequent hidden attributes: `note@type` (355k), `lb@ed` (326k), `pb@ed`,
      `pc@xml:id`, `pc@type`, `supplied@resp`/`@reason`/`@rendition`/`@source`,
      `add@place`/`@hand`, `del@type`/`@hand`/`@rend`, `gap@reason`/`@unit`/`@extent`,
      `num@type`/`@value`, `unclear@reason`/`@rend`, `div@type`/`@n`, `lb@rend`. Word
      attributes (`w@xml:id` 481k, `w@n`, `w@xml:lang`, `w@type`, `w@me:orig-lemma`)
      are annotations in the word panel.
    - **Any other element: `.name{…}`** gives `<name>…</name>` (content is shorthand,
      attributes from the panel), so nothing needs a dedicated form to be written.
    - Dedicated forms proposed (element, occurrences: shorthand):
      - `<seg>` 9,360: `&{…}`; `<surplus>` 424: `${…}`;
      - `<hi>` 11,946: `*{…}*` (decided; `/…/` would clash with `//` and `///`);
      - `<c>` 9,181: `.c{…}`; `<q>` 5,593: `.q{…}`; `<name>` 4,981: `.name{…}`;
        `<title>` 150: `.title{…}`; `<damage>` 19: `.damage{…}`; `<gloss>` 15:
        `.gloss{…}`; `<quote>`: `.quote{…}`; `<subst>` 49 (wraps a `<del>`/`<add>` pair,
        not in the handbook): `.subst{…}`;
      - names: `<persName>` 754: `.psname{…}`; `<forename>` 408: `.fname{…}`;
        `<placeName>` 166: `.plname{…}`; `<country>` 44: `.country{…}`; `<region>` 23:
        `.region{…}`; `<settlement>` 28: `.settlement{…}`. Perhaps also toggles in the
        word panel later, though they wrap several words. `<geogName>`, `<roleName>`
        and `<addName>` have no form yet (`.geogName{…}` etc. meanwhile);
      - `<sic>`/`<corr>` 1,543/1,229: `.corr{sic=corr}`, like `{mark=expansion}`;
        `<orig>`/`<reg>` 17 (transpositions, handbook ch. 9): `.trans{orig=reg}`. `resp`
        from the panel; how the pair is clicked apart from its words is open (a
        clickable symbol?);
      - `<rdg wit="…">` 5,105 (one file; `<app>`/`<lem>` around it): `.rdg[wit]{…}`.
        Multi-witness editions are otherwise out of scope; `wit` could move to the panel;
      - `<cb n="B"/>` 3,447: `///c=B` (decided; a plain page number can be any letters,
        so `///cB` is `<pb n="cB"/>`, and a page number starting with `c=` is braced);
      - `<s>` 8,426: `.s{…}`, the generic form: it wraps words nearly everywhere (8,419),
        and is empty in 7 places only (where `///s=1` was proposed);
      - `<space quantity="3"/>` 112: `.space[3]`; `<handShift n="hand1"/>` 100:
        `.hs{hand1}`.
    - Left as they are for now: `<l>` and `<lg>` (verse lines and stanzas; they wrap
      words rather than mark line ends like `<lb>`, so best edited in the XML tab),
      `<milestone>` (897, two files: an empty marker of a point, e.g. where a speech
      turn begins; XML only, decided), `<bibl>` and `<ref>`
      (front and back matter, for a future editor of those), `<anchor>`,
      `<me:textSpan>`, `<me:expunged>`, `<me:suppressed>`, `<fw>`, `<notatedMusic>`.
    - Notes keep `^{…}` (no second form); their type is set from the panel.
  - **Junicode as an optional editor font** (entities are shown as characters since
    0.8.0, set in Junicode).
  - **Cost of the breaking changes:** `syntax.rs`, `tokens.ts`, the grammar, the DSL
    corpus, the help dialog and the user guide change together. Imported projects pick up
    a new way of writing XML as shorthand when opened (`keep_as_written`); after 0.8.0,
    shorthand typed in new documents that would read differently needs the `.teis`
    format version raised and a conversion on load. XML and DSL must still read as the
    same tokens.

## Distribution

- **glib 0.18 (RUSTSEC-2024-0429)**: `cargo audit` warns about unsoundness in
  `glib::VariantStrIter` (fixed in glib 0.20). Tauri 2 (as of 2.12.7: wry, tao, muda,
  webkit2gtk 2.0) and our own Linux code use the GTK 3 bindings, whose last release is
  0.18, so it can't be updated until Tauri moves to GTK 4. Saga-Scribe doesn't use
  `VariantStrIter`.
- **Nightly Flatpak metainfo** (maintainer, `flatpak/`): a nightly Flatpak's AppStream
  data still lists the last release as its newest, so software centres show that version
  rather than the nightly. The app itself shows `nightly-<commit>` (Help > About). To
  fix it, the manifest would need to add a development release for the nightly to the
  installed metainfo; the CI build-flatpak job knows the name as
  `SAGA_SCRIBE_BUILD_VERSION`, but flatpak-builder doesn't pass the job's environment
  into the build, so it would have to reach the manifest another way (e.g. a file).
- **Flatpak remote**: As mentioned in the documentation, flathub distribution, if desired, would require the flatpak manifest and all related files to be untouched by agents. Given the rather specialized use-case for the app (almost 0 usage to someone not working with manuscripts, so basically worthless to genpop), setting up a flatpak remote on the server would probably be best for ensuring updates.
