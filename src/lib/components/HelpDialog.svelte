<script lang="ts">
    import { dialogFocus } from "$lib/utils/dialogFocus";
    import { tablist } from "$lib/utils/tabs";
    import { appVersion } from "$lib/version";
    //Icons
    import { X as CloseButton } from "@lucide/svelte";

    let {
        isopen = $bindable(false),
    }: {
        isopen?: boolean;
    } = $props();

    type TabId = "shortcuts" | "dsl" | "about";
    let activeTab = $state<TabId>("shortcuts");

    function handleClose() {
        isopen = false;
    }

    function handleBackdropClick(e: MouseEvent) {
        if (e.target === e.currentTarget) {
            handleClose();
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === "Escape") {
            handleClose();
        }
    }

    const shortcuts = [
        { keys: ["Ctrl", "S"], action: "Save project (.teis archive)" },
        { keys: ["Ctrl", "O"], action: "Open project or DSL file" },
        {
            keys: ["Ctrl", "Shift", "Z"],
            action: "Undo lemmatization (outside the editor)",
        },
        { keys: ["Ctrl", "Shift", "Y"], action: "Redo lemmatization" },
        { keys: ["Ctrl", "Z"], action: "Undo editor change" },
        { keys: ["Ctrl", "Y"], action: "Redo editor change" },
        {
            keys: ["Ctrl", "Shift", "Z"],
            action: "Redo editor change (in the editor)",
        },
        { keys: ["Ctrl", "F"], action: "Search and replace in editor" },
        { keys: ["F8"], action: "Word panel: next word marked for review" },
        { keys: ["Shift", "F8"], action: "Word panel: previous word marked for review" },
        { keys: ["F1"], action: "Open help" },
        { keys: ["Ctrl", "/"], action: "Open help (alternative)" },
        { keys: ["Escape"], action: "Close dialog" },
        { keys: ["← / →"], action: "Previous / next tab" },
    ];

    const editorShortcuts = [
        { keys: ["F3"], action: "Next search match" },
        { keys: ["Shift", "F3"], action: "Previous search match" },
        { keys: ["Ctrl", "A"], action: "Select all" },
        { keys: ["Ctrl", "D"], action: "Select word / next occurrence" },
        { keys: ["Alt", "↑"], action: "Move line up" },
        { keys: ["Alt", "↓"], action: "Move line down" },
        { keys: ["Ctrl", "Shift", "["], action: "Fold page at cursor" },
        { keys: ["Ctrl", "Shift", "]"], action: "Unfold page at cursor" },
    ];

    const dslSyntax = [
        { syntax: "//", output: "<lb/>", desc: "Line break" },
        {
            syntax: "//5",
            output: '<lb n="5"/>',
            desc: "Line break with number",
        },
        { syntax: "///1v", output: '<pb n="1v"/>', desc: "Page break" },
        {
            syntax: "//{56r}",
            output: '<lb n="56r"/>',
            desc: "Break number with letters or spaces",
        },
        { syntax: ".p", output: "</p><p>", desc: "New paragraph (standalone)" },
        { syntax: ".head{Prologus}", output: "<head><w>Prologus</w></head>", desc: "Heading, around its words" },
        {
            syntax: "k{:bar:=onun}gs",
            output: "k<am>&bar;</am>gs / k<ex>onun</ex>gs",
            desc: "Abbreviation: mark (facs) = expansion (dipl)",
        },
        {
            syntax: "hæn{=n}aR",
            output: "hæn<ex>n</ex>aR",
            desc: "Expansion without a mark",
        },
        {
            syntax: "k{=ono}n{:bar:=}gs",
            output: "kn<am>&bar;</am>gs / k<ex>ono</ex>ngs",
            desc: "Mark and expansion at different letters",
        },
        {
            syntax: "{:kbar:}gs",
            output: "<am>&kbar;</am>gs / k<ex>onun</ex>gs",
            desc: "Abbreviation with the store's expansion",
        },
        {
            syntax: "{kgr=konungr}",
            output: "<am>kgr</am> / <ex>konungr</ex>",
            desc: "Whole-word abbreviation",
        },
        {
            syntax: "[...]",
            output: '<gap reason="illegible"/>',
            desc: "Gap/lacuna",
        },
        {
            syntax: "[...3]",
            output: '<gap reason="illegible" quantity="3" unit="chars"/>',
            desc: "Gap with quantity",
        },
        {
            syntax: "[...3<ab>]",
            output: '<gap quantity="3"/><supplied>ab</supplied>',
            desc: "Gap with supplied text",
        },
        {
            syntax: "<text>",
            output: "<supplied>text</supplied>",
            desc: "Supplied text (may contain shorthand)",
        },
        {
            syntax: "<tveir menn>",
            output: "<supplied><w>tveir</w> <w>menn</w></supplied>",
            desc: "Supplied text over several words (a space in it; one word: < ok>)",
        },
        { syntax: "-{text}-", output: "<del>text</del>", desc: "Deletion (may contain shorthand)" },
        { syntax: "+{text}+", output: "<add>text</add>", desc: "Addition (may contain shorthand)" },
        {
            syntax: "^{note}",
            output: "<note>note</note>",
            desc: "Note/annotation",
        },
        {
            syntax: "?{text}?",
            output: "<unclear>text</unclear>",
            desc: "Unclear reading (may contain shorthand)",
        },
        { syntax: ".q{text}", output: "<q>text</q>", desc: "Any element by name (may contain shorthand)" },
        { syntax: "*{A}*", output: "<hi>A</hi>", desc: "Highlighting" },
        { syntax: "&{text}", output: "<seg>text</seg>", desc: "Segment" },
        { syntax: "${text}", output: "<surplus>text</surplus>", desc: "Surplus text" },
        {
            syntax: ".psname{…} .fname{…} .plname{…}",
            output: "<persName> <forename> <placeName>",
            desc: "Names",
        },
        {
            syntax: ".corr{ſagt=sagt}",
            output: "<choice><sic>ſagt</sic><corr>sagt</corr></choice>",
            desc: "Error and correction",
        },
        {
            syntax: ".trans{a b=b a}",
            output: "<choice><orig>a b</orig><reg>b a</reg></choice>",
            desc: "Transposition",
        },
        { syntax: ".rdg[AM70]{text}", output: '<rdg wit="AM70">text</rdg>', desc: "A witness's reading" },
        { syntax: ".space[3]", output: '<space quantity="3"/>', desc: "Space left in the manuscript" },
        { syntax: ".hs{hand2}", output: '<handShift new="hand2"/>', desc: "Change of hand (glued to letters: inside the word)" },
        { syntax: "///c=B", output: '<cb n="B"/>', desc: "Column break" },
        { syntax: ":thorn:", output: "&thorn;", desc: "Entity reference" },
        { syntax: "#.x.#", output: "<num>.x.</num>", desc: "Numeral" },
        {
            syntax: "ꝼæ\\;ðꝛ",
            output: "<w>ꝼæ;ðꝛ</w>",
            desc: "Character as text, part of the word",
        },
        {
            syntax: "|",
            output: "(word boundary)",
            desc: "Explicit word boundary",
        },
        {
            syntax: "upp~haf",
            output: "<w>upp haf</w>",
            desc: "One word written as two",
        },
        {
            syntax: "~//5",
            output: "(continuation + lb)",
            desc: "Word continues across line",
        },
        {
            syntax: "~///1v",
            output: "(continuation + pb)",
            desc: "Word continues across page",
        },
    ];
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isopen}
    <!-- Svelte complains about a11y issues here since this technically an interactive element with a click event. Since we are only handling the user clicking outside the modal dismiss the modal this should be fine. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onclick={handleBackdropClick}
        role="dialog"
        aria-modal="true"
        aria-labelledby="help-title"
        tabindex="-1"
        {@attach dialogFocus}
    >
        <div
            class="bg-base-100 rounded-lg shadow-xl w-full max-w-3xl mx-4 max-h-[85vh] flex flex-col"
        >
            <!-- Header -->
            <div
                class="flex items-center justify-between p-4 border-b border-base-300"
            >
                <h2 id="help-title" class="text-xl font-bold px-3 xl:text-2xl">Help</h2>
                <button
                    class="btn btn-ghost btn-sm btn-circle"
                    onclick={handleClose}
                    aria-label="Close help"
                >
                    <CloseButton size="16" strokeWidth="3" />
                </button>
            </div>

            <!-- Tabs -->
            <div
                class="tabs tabs-border px-5 py-2 xl:px-6 xl:py-4 justify-center"
                role="tablist"
                aria-label="Help topics"
                {@attach tablist}
            >
                <button
                    class="tab text-md xl:text-lg font-semibold"
                    class:tab-active={activeTab === "shortcuts"}
                    role="tab"
                    id="help-tab-shortcuts"
                    aria-selected={activeTab === "shortcuts"}
                    aria-controls="help-panel"
                    tabindex={activeTab === "shortcuts" ? 0 : -1}
                    onclick={() => (activeTab = "shortcuts")}
                >
                    Keyboard Shortcuts
                </button>
                <button
                    class="tab text-md xl:text-lg font-semibold"
                    class:tab-active={activeTab === "dsl"}
                    role="tab"
                    id="help-tab-dsl"
                    aria-selected={activeTab === "dsl"}
                    aria-controls="help-panel"
                    tabindex={activeTab === "dsl" ? 0 : -1}
                    onclick={() => (activeTab = "dsl")}
                >
                    DSL Syntax
                </button>
                <button
                    class="tab text-md xl:text-lg font-semibold"
                    class:tab-active={activeTab === "about"}
                    role="tab"
                    id="help-tab-about"
                    aria-selected={activeTab === "about"}
                    aria-controls="help-panel"
                    tabindex={activeTab === "about" ? 0 : -1}
                    onclick={() => (activeTab = "about")}
                >
                    About
                </button>
            </div>

            <!-- Content -->
            <div
                id="help-panel"
                class="py-4 px-8 overflow-y-auto flex-1"
                role="tabpanel"
                aria-labelledby="help-tab-{activeTab}"
                tabindex="0"
            >
                {#if activeTab === "shortcuts"}
                    <div class="space-y-6">
                        <!-- Application Shortcuts -->
                        <section>
                            <h3
                                class="text-lg font-semibold mb-3 text-primary xl:text-xl"
                            >
                                Application
                            </h3>
                            <div class="overflow-x-auto">
                                <table class="table table-sm">
                                    <thead>
                                        <tr class="text-md xl:text-lg">
                                            <th class="w-1/3">Shortcut</th>
                                            <th>Action</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {#each shortcuts as shortcut}
                                            <tr>
                                                <td>
                                                    <div
                                                        class="flex gap-1 text-sm xl:text-md"
                                                    >
                                                        {#each shortcut.keys as key, i}
                                                            <kbd
                                                                class="kbd kbd-sm xl:kbd-md"
                                                                >{key}</kbd
                                                            >
                                                            {#if i < shortcut.keys.length - 1}
                                                                <span
                                                                    class="text-base-content/80"
                                                                    >+</span
                                                                >
                                                            {/if}
                                                        {/each}
                                                    </div>
                                                </td>
                                                <td class="text-xs xl:text-sm">
                                                    {shortcut.action}
                                                </td>
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            </div>
                        </section>

                        <!-- Editor Shortcuts -->
                        <section>
                            <h3 class="text-lg font-semibold mb-3 text-primary xl:text-xl">
                                Editor
                            </h3>
                            <div class="overflow-x-auto">
                                <table class="table table-sm">
                                    <thead>
                                        <tr class="text-md xl:text-lg">
                                            <th class="w-1/3">Shortcut</th>
                                            <th>Action</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {#each editorShortcuts as shortcut}
                                            <tr>
                                                <td>
                                                    <div class="flex gap-1 text-sm xl:text-md">
                                                        {#each shortcut.keys as key, i}
                                                            <kbd
                                                                class="kbd kbd-sm xl:kbd-md"
                                                                >{key}</kbd
                                                            >
                                                            {#if i < shortcut.keys.length - 1}
                                                                <span
                                                                    class="text-base-content/80"
                                                                    >+</span
                                                                >
                                                            {/if}
                                                        {/each}
                                                    </div>
                                                </td>
                                                <td class="text-xs xl:text-sm">
                                                    {shortcut.action}
                                                </td>
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            </div>
                        </section>

                        <p class="text-sm text-base-content/80 mt-4 xl:text-md">
                            <strong>Note:</strong> On macOS, use
                            <kbd class="kbd kbd-xs">Cmd</kbd> instead of
                            <kbd class="kbd kbd-xs">Ctrl</kbd>.
                        </p>
                    </div>
                {:else if activeTab === "dsl"}
                    <div class="space-y-4">
                        <p class="text-sm text-base-content/80 xl:text-md">
                            The DSL (Domain-Specific Language) provides
                            shorthand notation for TEI-XML transcription. Type
                            DSL syntax in the editor and it compiles to TEI-XML.
                        </p>

                        <div class="overflow-x-auto">
                            <table class="table table-sm">
                                <thead>
                                    <tr class="text-sm xl:text-md ">
                                        <th>DSL Syntax</th>
                                        <th>TEI-XML Output</th>
                                        <th>Description</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {#each dslSyntax as item}
                                        <tr>
                                            <td>
                                                <code
                                                    class="bg-base-200 px-1.5 py-0.5 rounded text-sm font-mono"
                                                    >{item.syntax}</code
                                                >
                                            </td>
                                            <td>
                                                <code
                                                    class="text-xs text-primary font-mono break-all"
                                                    >{item.output}</code
                                                >
                                            </td>
                                            <td class="text-sm">{item.desc}</td>
                                        </tr>
                                    {/each}
                                </tbody>
                            </table>
                        </div>

                        <div class="mt-4 p-3 bg-base-200 rounded-lg">
                            <h4 class="font-semibold mb-2">Entity Browser</h4>
                            <p class="text-sm text-base-content/80">
                                Click the <strong>ꝥ</strong> button in the editor
                                header to browse and insert MENOTA/MUFI character
                                entities. Use the search box to filter by name or
                                description.
                            </p>
                        </div>

                        <div class="p-3 bg-base-200 rounded-lg">
                            <h4 class="font-semibold mb-2">
                                Multi-Level Transcription
                            </h4>
                            <p class="text-sm text-base-content/80">
                                When using the MENOTA template, each word is
                                automatically wrapped with three transcription
                                levels: <code class="text-xs"
                                    >&lt;me:facs&gt;</code
                                >
                                (facsimile),
                                <code class="text-xs">&lt;me:dipl&gt;</code>
                                (diplomatic), and
                                <code class="text-xs">&lt;me:norm&gt;</code>
                                (normalized).
                            </p>
                        </div>
                    </div>
                {:else if activeTab === "about"}
                    <div class="space-y-4">
                        <div class="text-center py-4">
                            <h3 class="text-2xl font-bold">Saga-Scribe</h3>
                            <p class="text-base-content/80">
                                {appVersion}
                            </p>
                        </div>

                        <p class="text-sm">
                            A desktop application for scholarly manuscript
                            transcription, producing TEI-XML with MENOTA
                            (Medieval Nordic Text Archive) extensions.
                        </p>

                        <div class="divider"></div>

                        <div class="space-y-2">
                            <h4 class="font-semibold">Features</h4>
                            <ul
                                class="text-sm space-y-1 list-disc list-inside text-base-content/80"
                            >
                                <li>Custom DSL for efficient transcription</li>
                                <li>
                                    Multi-level transcription (facsimile,
                                    diplomatic, normalized)
                                </li>
                                <li>~1,980 MENOTA/MUFI character entities</li>
                                <li>
                                    ONP dictionary integration with
                                    lemmatization
                                </li>
                                <li>
                                    Project archives (.teis) bundling all work
                                </li>
                                <li>Real-time preview as you type</li>
                            </ul>
                        </div>

                        <div class="divider"></div>

                        <div class="space-y-2">
                            <h4 class="font-semibold">License</h4>
                            <p class="text-sm text-base-content/80">
                                GPL-3.0-or-later
                            </p>
                        </div>

                        <div class="space-y-2">
                            <h4 class="font-semibold">Documentation</h4>
                            <p class="text-sm text-base-content/80">
                                See <code>docs/user-guide.md</code> for detailed
                                documentation.
                            </p>
                        </div>

                        <div
                            class="text-center text-sm text-base-content/80 mt-6"
                        >
                            Made with ❤️ in Norway
                        </div>
                    </div>
                {/if}
            </div>

            <!-- Footer -->
            <div
                class="flex items-center justify-end p-4 border-t border-base-300"
            >
                <button class="btn btn-primary btn-sm" onclick={handleClose}>
                    Close
                </button>
            </div>
        </div>
    </div>
{/if}
