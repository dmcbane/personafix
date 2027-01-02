# Harness Backlog — ordered work queue

The autonomous driver reads this file top-to-bottom, picks the first `todo` item whose
`deps` are all `done`, runs the per-item micro-cycle (TDD → implement → verify →
adversarial review → commit), then updates the item's status here. State lives on disk so
any run can be killed and resumed (see `driver.workflow.js`).

**Per-item micro-cycle** (driver-enforced):
1. mark `doing`
2. write/enable the failing test named in `accept` (must fail first — TDD)
3. implement until the named gates are green (L0+L1, plus L2/L3 where stated)
4. adversarial review: a second agent checks the diff for spec-gaming — weakened asserts,
   new `todo!()`/`unwrap()`/`unimplemented!()`, swallowed errors (your CLAUDE.md rules)
5. green & clean → bump version + changelog (semver), commit + push, mark `done`
6. red after **2** attempts → mark `parked`, journal why, continue (your chosen guardrail)

Status: `todo` · `doing` · `done` · `parked`

---

## P1 — Game data (unblocks everything UI)

- id: P1-1  status: done   deps: []
  desc: Locate ChummerGenSR4 data repo; confirm license/redistribution. Document findings.
  accept: a note in `docs/dev-journal/` records the source + license decision; `vendor/`
          and `game_data.db` added to `.gitignore`.
  note: HUMAN CHECKPOINT — licensing is a judgment call; loop should stop and ask if unsure.

- id: P1-2  status: done   deps: [P1-1]
  desc: Clone vendor data into `vendor/`, run `make migrate` to produce `game_data.db`.
  accept: L3a — `game_data.db` exists and the data-smoke test (P0-5) returns non-empty
          SR4 skills + qualities.

- id: P1-2b status: done   deps: [P1-1]
  desc: FALLBACK if P1-2 blocked — hand-author a small SR4 seed dataset (5 metatypes,
        ~40 skills, ~30 common qualities, a few weapons/armor/augs) as a migration or fixture.
  accept: L3a green using the seed.

## P0 — Oracle scaffolding (mostly done in bootstrap)

- id: P0-5  status: done   deps: []
  desc: Add the L3a data-smoke test: given a `game_data.db` path (env var or fixture),
        assert `query_skills_db`/`query_qualities_db` return non-empty, well-formed rows.
        Mark `#[ignore]` with a loud reason until P1 provides the DB.
  accept: test compiles; ignored with documented reason; un-ignored it would exercise the
          real query path end to end.

## P4 — Conflict detection (your explicit goal; pure-core, no data dependency)

- id: P4-1  status: done   deps: []
  desc: Detect mutually-incompatible qualities in `SR4Rules::validate_creation`, using the
        existing `Quality::incompatible_with` field. Report as `Warning` (don't block).
  accept: remove `#[ignore]` from `incompatible_qualities_are_reported_as_warning`
          (`crates/core/tests/conflict_detection.rs`) and make it pass — gate L1.

- id: P4-2  status: done   deps: []
  desc: Detect essence overage (augmentations whose graded essence cost drives essence
        <= 0) in `validate_creation`. Reuse `calculate_essence`. Report as `Error`.
  accept: un-ignore `essence_overage_is_reported_as_error` and make it pass — gate L1.

- id: P4-3  status: done   deps: []
  desc: Detect magic + resonance set simultaneously in `validate_creation`. Report `Error`.
  accept: un-ignore `magic_and_resonance_together_is_reported_as_error` and pass — gate L1.

- id: P4-4  status: done   deps: [P4-1, P4-2, P4-3]
  desc: Surface conflicts in the builder UI — severity-colored, non-blocking banner.
  accept: L3b smoke shows a warning/error rendered for a conflicting draft + L4.

## P2 — Data layer hygiene

- id: P2-1  status: done   deps: [P1-2]
  desc: Either delete the dead `SqliteGameDataRepository` `todo!()` stubs in
        `crates/data/src/sqlite.rs`, or implement them to match the desktop query layer.
  accept: no `todo!()` remain in `crates/data`; L0+L1 green. (Low priority — not on app path.)

## P3 — Builder UI completeness (SR4)

- id: P3-1  status: done   deps: [P1-2]
  desc: Wire Skills + Qualities panels to real `game_data.db` (replace any seeded data).
  accept: L3b smoke: open builder, skill/quality lists are non-empty + L4.

- id: P3-2  status: done   deps: [P1-2]
  desc: Add Augmentations panel (essence cost + grade), mirroring `QualityPanel`.
  accept: L3b smoke + L4.

- id: P3-3  status: done   deps: [P1-2]
  desc: Add Gear/Weapons/Armor panel.
  accept: L3b smoke + L4.

- id: P3-4  status: done   deps: []
  desc: Add Contacts panel (connection/loyalty, 1 BP per point).
  accept: L3b smoke + L4.

- id: P3-5  status: done   deps: [P1-2]
  desc: Add Magic panel (spells + adept powers).
  accept: L3b smoke + L4.

- id: P3-6  status: done   deps: []
  desc: Character list / load screen (uses existing `list_characters` + `get_character`).
  accept: L3b smoke: create two characters, reopen one + L4.

## P5 — Career play

- id: P5-1  status: done   deps: [P3-6]
  desc: UI to apply ledger events (karma/nuyen received/spent) via `apply_event`.
  accept: L2 round-trip already exists; add L3b smoke + L4.

- id: P5-2  status: done   deps: [P5-1]
  desc: UI for skill/attribute improvement (show karma cost from rules engine).
  accept: L3b smoke + L4.

- id: P5-3  status: done   deps: [P5-1]
  desc: Career timeline / ledger view (uses `get_ledger`).
  accept: L3b smoke + L4.

## P6 — UI polish + SR5 completeness

- id: P6-1  status: done   deps: []
  desc: Panel layout consistency — Qualities, Augs, Gear, and Magic panels should
        mirror the Skills panel layout: filters on top, search field, drop-down +
        Add button for selection, equipped/selected list at the bottom.
        Contacts keeps add-form at top, list below.
  accept: L4 spot-check across all 5 panels in SR4 and SR5 mode.

- id: P6-2  status: done  deps: []
  desc: SR5 Awakened subtype enforcement — priority A/B/C/D for magic_or_resonance
        distinguishes Magician / Adept / Mystic Adept / Technomancer. The PriorityPanel
        shows descriptive text but does not gate spells vs adept powers vs complex forms.
        MagicPanel should show spells for Magicians, adept powers for Adepts, complex
        forms for Technomancers.
  accept: L1 test in sr5.rs; L4 with each archetype.

- id: P6-3  status: done  deps: []
  desc: SR5 special attribute pool — metatype priority A/B/C gives 13/11/9 special
        attribute points used to raise Magic/Resonance above starting rating or Edge
        above racial minimum. Currently Magic is hard-set to the starting value; the
        special pool is not tracked or spent.
  accept: L1 test (special pool budget validated); SummaryBar shows pool used/total;
          AttributePanel lets the player allocate remaining special points.

- id: P6-4  status: done  deps: [P6-2]
  desc: SR5 contacts at creation — SR5 uses a Charisma × 3 free contact pool
        (connection + loyalty points distributed freely up to the cap); excess costs
        1 karma per point. Currently contacts cost 1 karma/point unconditionally (SR4
        model). The ContactPanel should show the free pool and flag karma overflow.
  accept: L1 test in sr5.rs (contact pool validated); ContactPanel shows pool + overflow.

- id: P6-5  status: done  deps: [P6-2]
  desc: SR5 adept powers panel — currently MagicPanel only shows spells. Adepts (magic
        priority A/B for Adept or Mystic Adept) need a power point pool and adept power
        list instead of (or alongside) the spell list.
  accept: L4 — adept can add powers, pool consumed correctly.

## P10 — Gameplay tools

- id: P10-1  status: done  deps: [P9-1]
  desc: Dice roller / test calculator — SR4/SR5 uses dice pool mechanic (roll N d6,
        each 5 or 6 is a hit). Roller needs: manual pool entry, one-click roll from
        a character's skill+attribute pool, individual die face display (hit/miss/one),
        hit count, glitch detection (>half dice are 1s = glitch; glitch + 0 hits =
        critical glitch), roll history log. Accessible from saved character sheet.
  accept: L0 (tsc clean); L4 — roll from a skill pool, confirm hits and glitch
          detection correct.

- id: P10-2  status: done  deps: []
  desc: SR5 parity checklist — draft docs/sr5-parity-checklist.md mirroring the SR4
        file, covering priority creation flow, all panel completeness, contacts, karma
        improvement, complex forms, and any SR5-only checks not in the SR4 list.
  accept: file exists with all SR5-specific items checked or marked todo.

- id: P10-3  status: done  deps: [P1-2]
  desc: Vehicles migration — vehicles table exists in schema but is empty. Parse
        vehicles.xml and vehicles5.xml from vendor/, seed the DB, add query IPC command
        and a basic vehicle browser panel (category, speed, handling, pilot, body).
  accept: L3a smoke asserts vehicles non-empty; panel shows in builder.

- id: P10-4  status: done  deps: [P9-1]
  desc: Print/export character sheet — generate a printable HTML or PDF summary of the
        saved character (name, edition, metatype, attributes, skills, equipment, career
        stats). Tauri shell_open on a temp file, or print via window.print() on a styled
        hidden div. No Rust changes needed.
  accept: L4 — trigger print from saved sheet view, printable layout renders correctly.

## P11 — Character depth

- id: P11-1  status: done  deps: []
  desc: Knowledge/language skills — currently absent from the model entirely.
        Requires a DB migration (knowledge_skills_json column), KnowledgeSkill model
        type in core, CharacterBase field update, IPC save/load update, TypeScript types,
        and a UI panel. Knowledge skills are free-form (player-defined name + category +
        rating); pool = (INT+LOG)/2 rounded down in SR5 as free points at creation.
        Categories: Academic, Interest, Language, Professional, Street, Technical.
  accept: L0+L2 (roundtrip save/load); L4 — add a knowledge skill, save, reload, confirm visible.

- id: P11-2  status: done  deps: []
  desc: Character notes — free-text backstory/run-log field per character. Single
        `notes_json` (or TEXT) column in character_base; textarea in builder and saved
        sheet; saved/loaded with the character.
  accept: L0+L2; L4 — type notes, save, reload, confirm notes persist.

- id: P11-3  status: done  deps: [P5-1]
  desc: Contact karma improvement — career view currently has no way to spend karma
        improving contact connection or loyalty. Add "Improve" buttons to contacts in
        SavedCharacterView (cost: new rating in karma per the SR5 rulebook).
  accept: L4 — improve a contact, confirm karma deducted and contact updated.

- id: P11-4  status: done  deps: []
  desc: Bioware essence halving audit — parity checklist flags this as unimplemented,
        but Chummer's bioware XML already stores effective essence (halved), so the
        grade_multiplier-only engine may already be correct. Audit by cross-referencing
        a known bioware (Cat's Eyes 0.1E) vs cyberware equivalent, update the parity
        checklist to reflect the finding.
  accept: Journal entry confirming data is pre-halved or documenting the fix applied.

## P12 — Polish & completeness

- id: P12-1  status: done  deps: [P6-2]
  desc: Magician tradition sub-selection — SR5 Magicians can follow Hermetic or Shaman
        (or other) traditions affecting drain attribute and linked skills. Currently
        magic_tradition stores only the archetype (Magician/Adept/etc.); there is no
        sub-tradition field. Add `tradition_name` to CharacterBase (nullable string),
        a selector in MagicPanel for SR5 Magicians/Mystic Adepts showing Hermetic/Shaman/
        Other, and display it on the saved sheet. SR4 has no equivalent (SR4 uses totem/
        tradition in qualities instead). No rules engine impact for now — just capture the
        choice for display/roleplay.
  accept: L0+L2 (roundtrip); L4 — SR5 Magician can select Hermetic, sheet shows it.

- id: P12-2  status: done  deps: [P5-1]
  desc: Initiation & Submersion (career) — Awakened characters can initiate to raise
        Magic above racial limit (cost: 10 + (grade × 3) karma); Emerged characters
        submerge similarly for Resonance. Add an "Initiate/Submerge" button in career
        view, apply via a new `Initiated` / `Submerged` ledger event that bumps the
        grade and deducts karma. Display initiation grade on the character sheet.
  accept: L1 (karma cost test); L4 — initiate a Magician, confirm grade increments
          and karma deducted.

- id: P12-3  status: done  deps: []
  desc: Effective armor display — SR5 armor stacking: only the highest armor rating
        counts fully; each additional piece contributes half its rating (rounded down).
        Currently SavedCharacterView shows raw armor value. Add a derived
        `effective_armor` display in the stat block that applies the stacking rule.
        SR4 rule: full stacking allowed (display sum).
  accept: L1 test in sr5.rs for stacking; L4 — equip two armors, confirm effective
          total shown correctly.

- id: P12-4  status: done  deps: []
  desc: Specializations on existing skills — SkillPanel lets you add skills with a
        rating, but there is no way to add a specialization (+2 dice) to an already-added
        skill. Add a "+" specialization button per skill row; a small text input to name
        it; store in Skill.specializations. SR4 cost: 2 BP; SR5: 5 karma (can add at
        creation or career). Display as a chip under the skill in the sheet.
  accept: L0+L2; L4 — add a specialization to Pistols, reload, confirm visible.

## P8 — SR5 Technomancer

- id: P9-1  status: done  deps: [P8-1]
  desc: Character sheet completeness — SavedCharacterView currently shows only attributes,
        derived stats, and career events. Equipment (qualities, augmentations, spells,
        adept powers, complex forms, contacts, weapons, armor) is saved to the DB but
        never displayed. Also fixes a silent save bug: DraftAdeptPower.cost was typed
        as string in TypeScript but i32 in Rust, causing serde rejection on any save
        with adept powers. Fix cost type to number (centessences), expand
        ComputedCharacter.base to include all fields, add collapsible sheet sections,
        and add nuyen-spend event button.
  accept: L0 (tsc clean); L4 — save an adept character and confirm the sheet shows
          adept powers (not blank); save/reload a character with spells, contacts, and
          armor and confirm all visible.

- id: P8-1  status: done  deps: [P6-2]
  desc: SR5 complex forms panel — Technomancers need a complex form browser.
        complexforms.xml has 38 entries already in game_data.db schema but table is
        empty. Pipeline: parse XML (fv → fading field) → seed DB → IPC command →
        gameDataStore → characterStore → MagicPanel replaces placeholder with real
        browser. Resonance rating acts as a cap on complex forms learned (SR5 p. 251).
  accept: L3a smoke extended to assert complex_forms non-empty; L4 — Technomancer
          can browse and add complex forms, count shown vs Resonance cap.

## P7 — Accessibility & settings

- id: P7-1  status: done  deps: []
  desc: Settings panel — color theme switcher and font selector with accessibility focus.
        Themes: Cyber Dark (default), High Contrast, Colorblind R/G safe (Deuteranopia),
        Colorblind B/Y safe (Tritanopia), Light. Fonts: Fira Code mono (default), System
        sans-serif, OpenDyslexic (bundled as OTF in public/fonts/). Font size stepper
        (sm/md/lg/xl). Settings persisted in localStorage. Themes via CSS custom
        properties on html[data-theme]; opacity variants use rgb-channel format in
        tailwind.config.js. Settings toggle accessible from both the home screen and the
        character builder header.
  accept: settingsStore unit test (theme/font/size set → state + localStorage key);
          L4 spot-check: switch each theme, verify opacity variants render translucent
          (bg-cyber-green/20 class), switch to OpenDyslexic, switch font sizes.

- id: P7-2  status: done  deps: [P7-1]
  desc: Theme editor, as in dataslab. Own themes are complete copies in the settings, so a later version of a
        built-in one doesn't change them. Colors that are hard to read are named, not refused; the built-in
        themes have some too, listed in `apps/desktop/test/themes.test.mjs`. **0.151.0**
  accept: `themes.test.mjs`; browser scenario `themes.mjs`.

---

# Chummer parity (4e / 5e / 6e) — started 2026-12-25

Ground rules for every item and every agent brief:
- **Licensing:** Chummer is GPL-3, personafix is MIT/Apache. Learn behaviour, formulas and file
  formats from the source; write original code. Never translate the C#. Never commit vendor data.
- **6e:** data comes from Dale's own books, as PDFs in `vendor/6e-books/` (core rulebook, Hong Kong printing, and
  the Sixth World Companion; Firing Squad and the city chapters of the Berlin and Seattle printings are there
  too, but not read yet, see PF-10 and PF-19). `vendor/chummer6e` only cross-checks. This
  repository is public: extracted data goes in the ignored `vendor/sr6-book/`, and no table, text or
  real entry from the books may be in code, tests, documents or `coverage.md`. Rules get a page
  reference and our own words. Leave gaps visibly empty; never fill them from memory or with 5e items.
  Ask Dale before adopting anything from that fork that conflicts with the 5e version.
- **Unknown data is loud:** an unhandled bonus or requirement is reported as unsupported, not dropped.
- Explore vendor code with the `graphify` CLI. Use absolute paths: each `vendor/*` is its own git repo.
- Parallel agents each get a worktree with `vendor`, `game_data.db` and `node_modules` linked in (listed in `.git/info/exclude`); merge and release one at a time.
- Gate: `cargo test --workspace -- --include-ignored`, clippy, fmt, `tsc`.

## PA — Foundations (serial)
- id: PA-1  status: done   deps: []            desc: `Edition::SR6` through model, schema and loaders.
- id: PA-2  status: done   deps: [PA-1]        desc: Generic catalogue holding every Chummer item and field.
- id: PA-3  status: done   deps: [PA-2]        desc: Expression evaluator (ratings, costs, availability).
- id: PA-4  status: done   deps: [PA-2, PA-3]  desc: Requirement evaluator (`required` / `forbidden`). **0.55.0.** Undecided conditions are listed in `crates/data/tests/requirement_coverage.rs`.
- id: PA-5  status: done   deps: [PA-2, PA-3]  desc: Structured effects from `<bonus>`, resolved from every owned item, plus generated coverage report with ratchet. **Status (0.53.0):** engine, stacking, limits and limbs done; see `docs/parity/coverage.md` for tags still unsupported. On sheets since 0.59.0; skills, limits and attribute tests since 0.62.0. What is left is in PF-1, PF-2, PF-7, PF-9 and PF-34.
- id: PA-6  status: done   deps: [PA-2]        desc: Data-driven metatypes and metavariants (importer currently drops metavariant silently). **0.54.0.** Granting racial qualities waits for PA-8.
- id: PA-7  status: done   deps: [PA-2]        desc: Build method field: BP, Karma, Priority, Sum-to-Ten, Life Modules. SR5 special points and starting Magic done in 0.55.1; Sum-to-Ten and priority arrays done in 0.56.0. SR4 build points and Karma complete in 0.57.0. SR5 karma ledger and Karma builds done in 0.58.0 (all 27 saved balances and 34 Essence totals match; the samples include no Karma build, so that method is only unit-tested). Life Modules done in 0.61.0 (not exported to Chummer yet).
- id: PA-8  status: done   deps: [PA-5]        desc: Nested owned items and generic acquire/modify/remove ledger events. **0.59.0**: item trees, prices, effects on sheets, import and builder done; attributes match every save, and money matches 133 SR4 and 27 SR5 characters. Ledger events, shopping in play and opening balances done in 0.60.0. Capacity done in 0.64.0. The rest (mounts, slots, foci, custom drugs, schooling) came with PC-4, PC-5, PC-8, PC-9 and PC-10.
- id: PA-9  status: done   deps: []            desc: Split `commands.rs`, `characterStore.ts`, `SavedCharacterView.tsx` by area. Left over: PF-9.

## PB — Oracle
- id: PB-1  status: done   deps: [PA-5, PA-6]  desc: All `.chum5` samples: computed attributes equal Chummer `<totalvalue>`. `crates/import-export/tests/sr5_attribute_oracle.rs`: no differences; two of the files are taken to have five limbs.
- id: PB-2  status: done   deps: [PA-5, PA-6]  desc: SR4 `.chum` import, checked the same way against the bundled NPC saves. **0.57.0**: all 398 saves import; 14 of 16 archetypes total 400 BP, the other 2 predate the Uncouth cost. Items inside items, foci, spirits, martial arts, initiation and lifestyles are listed in the notes, not imported (PA-8 and later).

## PC — Feature areas (template slice first, then parallel agents)
- id: PC-1  status: done   deps: [PA-5, PA-8, PA-9]  desc: TEMPLATE — qualities end to end. **0.63.x**: granted and racial ones (checked against the saves), repeats, pick lists, changes in play.
- id: PC-2  status: done   deps: [PC-1]  desc: Creation methods for each edition. See PA-7; SR6 is PC-15.
- id: PC-3  status: done   deps: [PC-1]  desc: Skills, groups, knowledge skills, specialisations, martial arts. **0.68.0.** What was left came with PC-17.
- id: PC-4  status: done   deps: [PC-1]  desc: Gear with nesting, commlinks/cyberdecks, programs, drugs. **0.70.0.** What was left came with PC-17.
- id: PC-5  status: done   deps: [PC-1]  desc: Weapons with accessories, ammo, recoil and range. **0.66.0.** Left: special modification limit. Paired and vehicle weapons done in 0.70.0.
- id: PC-6  status: done   deps: [PC-1]  desc: Armor and armor mods.
- id: PC-7  status: done   deps: [PC-1]  desc: Cyberware/bioware grades, capacity, suites, limbs. **0.70.0.** What was left came with PC-17.
- id: PC-8  status: done   deps: [PC-1]  desc: Vehicles, drones, mods, weapon mounts. **0.65.0.** Left: rating changes in play, drone initiative, Matrix damage, Smartsoft, SR4 sensor upgrade and commlink limits. The shop lists same-named mods once, hiding the second Chameleon Coating.
- id: PC-9  status: done   deps: [PC-1]  desc: Magic: traditions, mentors, spirits, foci, rituals, initiation, metamagic, powers. **0.67.0.** Left: custom traditions; a spell as a free lesson; SR5 power points bought in play.
- id: PC-10 status: done   deps: [PC-1]  desc: Resonance: streams, sprites, complex forms, submersion, echoes, paragons. **0.69.0.** Left: options of SR4 forms, limits of echoes, SR5 schooling for submersion, a Matrix damage track.
- id: PC-11 status: done   deps: [PC-1]  desc: Lifestyles, contacts, calendar, expenses, reputation. **0.81.0.** Left: SR6 heat between factions, prices for buying and fencing, upkeep of groups, time limits of favours and lying low, healing by lifestyle; SR5 cities and districts; pictures and colours of contacts.
- id: PC-12 status: done   deps: [PC-1]  desc: Critters, critter powers, A.I.s and other special metatypes. **0.85.0.** Left: cyberzombies at creation; SR4 initiative cap of critters and options of A.I. programs; SR6 sprites as characters; a possessed body has no portrait, details or reputation of its vessel.
- id: PC-13 status: done   deps: [PC-1]  desc: House-rule settings, sourcebook selection, custom data, packs. **0.83.0.** Left: PC-23.
- id: PC-23 status: done   deps: [PC-12, PC-13] desc: The rest of the house rules (`docs/parity/house-rules.md`, "not done"); rules of a settings file for imported characters; presets with their books and custom folders; kits from characters in play. **0.88.0.** Left: a formula for Essence costs (`essencemodifierpostexpression`); SR5 sustained spells in Chummer files.
- id: PC-14 status: done   deps: [PC-1]  desc: Sheets, PDF export, `.chum`/`.chum5` round trip. **0.84.0.** Left: tried on Linux only; Chummer's own XSL sheets are not supported.
- id: PC-17 status: done   deps: [PC-1]  desc: Bonuses of player characters still unsupported in `coverage.md`: movement, critter and optional powers of playable metatypes, `disablequality`, `addware`, `addgear`, limits on spells and metamagics, and small ones. Contacts, fame and reputation belong to PC-11. **0.73.0.** Left: `improvesensor` (swap the sensor by hand), Matrix damage and the grants of life modules when a Chummer file is read back, SR6 Edge in play.
- id: PC-15 status: done   deps: [PC-1]  desc: SR6 characters, first path: from priorities to a character that can be saved, reopened and advanced. Priority rows travel with the draft like `racial_limits`; they don't go in code. **0.72.0.** Left: raising contacts with karma (no price found), quality requirements, metagenic and Infected qualities, Magic ranges of metasapients, two printed characters with unexplained numbers (see `sr6_samples.rs`).
- id: PC-18 status: done   deps: [PC-15, PC-16] desc: SR6 gear: shop, weapons with attack ratings, armor, augmentations, vehicles and drones. **0.74.0.** Left: effects marked `partly` or in prose, dice pools of single limbs, unexplained numbers of the printed characters (listed in `expected/characters.json`).
- id: PC-19 status: done   deps: [PC-15, PC-16] desc: SR6 magic: spells, rituals, powers, traditions, mentors, spirits, foci, initiation. **0.75.0.** Left: reagents outside preparations, damage of spirits, foci made by enchanting, category foci for rituals built on a spell, Edge effects of mentors.
- id: PC-20 status: done   deps: [PC-18] desc: SR6 Matrix: commlinks, decks, programs, Matrix actions, technomancers. Dale asked for PC-18, PC-19 and PC-20 in this order. **0.76.0.** Left: autosofts emulated by a form, drain limit of Focused Concentration for fading.
- id: PC-21 status: done   deps: [PC-15, PC-18, PC-19, PC-20] desc: What SR6 still lacked. **0.82.0.** Left: martial arts (PF-17; Firing Squad is here now); racial powers of metasapients (PC-12); a better suit for the dog drone (core p. 299); tools, cameras and sensor functions have a description but no number in the app.
- id: PC-22 status: dropped deps: [] desc: Chummer files for SR6. No Chummer has them: the Chummer6e fork writes `SR5` into every save, and apart from about 70 entries its data and rules are SR5's. SR6 characters move as JSON (tested in `commands/sr6.rs`).
- id: PC-16 status: done   deps: [PA-2]  desc: Read the SR6 books into the catalogue: PDF to `vendor/sr6-book/*.json`, and from there with `make migrate`. **0.71.0.** Left: equipment packs of the Companion, weaknesses of critters.

## PD — Platform (last)
- id: PD-1  status: done   deps: [PC-13] desc: Data editor. **0.87.0.** Left: notes on qualities, spells and powers can not be seen or edited; bonuses by hand that bring qualities or powers; trying spells, lifestyles and critters on a character.
- id: PD-2  status: done   deps: [PC-14] desc: Translations. **0.89.0:** foundation, names and part of German. **0.90.0:** all of German. **0.91.0:** fr, ja, pt-BR, zh-CN. **0.152.0:** es, without names of gear, spells, qualities and the like, as Chummer has none. No native speaker has read them.
- id: PD-3  status: done   deps: [PC-14] desc: Plugin system. **0.86.0.** Left: proposals for gear, qualities, spells, damage and new skills; plugins during creation; `make test-plugins` in CI.
- id: PD-4  status: done   deps: [PC-14] desc: Online character hub: a server for each group, invitations, no accounts, private by default (`docs/hub.md`). **0.92.0.** Left: tried on Linux only; the second process that lays out pages has no memory limit on macOS.

## PF — Gaps against the rulebooks (review of 2026-12-27)
The rules and items of our books were compared with the code and the catalogue, not without holes (see the end): 11 texts of SR4 (the other
SR4 PDFs only by searching for prices and stat blocks), 8 books of SR5, and for SR6 the core book, the Companion,
Firing Squad and three city chapters. The findings came from reading, not from running the app, so **start each item
by reproducing the gap in a failing test, and close the item if there is none.** Names, page lists and evidence are in the
ignored `vendor/gap-reports/{sr4,sr5,sr6,leftovers}.md`; numbers such as "sr6 F10" are rows there. "Left" notes above
that are still open have an item here or are named under "Left out" with the reason.

Order: wrong numbers and characters that can't be made (PF-1 to PF-9), Firing Squad and cities (PF-10 to PF-20), playing
(PF-21 to PF-28), then small things (PF-29 to PF-35), then what Dale added (PF-40 and up).

### Wrong now
- id: PF-1  status: done   deps: []        desc: SR5 Damage Compensators: wound penalties start later by the rating (core p. 460); `sharedthresholdoffset` in `effects.rs`. **0.92.1.**
  accept: rating 3 ignores 3 boxes in all, on one track or split between both where it helps most: 3 and 4 give no penalty, 5 and 5 give -1; the line is gone from `coverage.md`.
- id: PF-2  status: done   deps: []        desc: SR5 natural Magic of mundane Infected, metasapients and shapeshifters (Run Faster p. 102, 141): `EnableAttribute` is compiled but never used. SR4 has the same tag (`addattribute`); read its rule first (Runner's Companion). **0.92.2** (`engine/natural_magic.rs`); the changing Essence of the Infected is PF-51.
  accept: a mundane character of such a metatype has Magic 1, can raise it, and pools with Magic use it; Magic priority replaces it.
- id: PF-3  status: done   deps: []        desc: SR5 Aspected Magicians in all build methods (core p. 65, 69): one skill group, free group at priority, no other magical groups. `sr5_priority.rs`, `PriorityPanel.tsx`, `characterStore.ts`. **0.93.0**; the lesser talents of other books are PF-52.
  accept: one of each of the three kinds can be made by Priority, Sum-to-Ten, Karma and Life Modules; skills outside the group are refused; round trip through `.chum5`.
- id: PF-4  status: done   deps: [PF-2]    desc: SR5 shapeshifters have two sets of attributes, animal and metahuman, bought together and raised separately in play (Run Faster p. 102-105). **0.94.0**; what differs in dice pools and natural weapons is PF-53.
  accept: both forms are on the sheet with their own limits; raising one leaves the other alone; old characters open unchanged.
- id: PF-5  status: done   deps: []        desc: SR6 numbers: the bioware gland that raises physical attributes also raises lifestyle costs (core p. 292-293; a correction with `lifestylePercent`), hardened limbs do more damage from Strength 7 (p. 290-291; needs a field for damage by Strength), and the smaller ones of sr6 C3. **0.94.1**; needs `make migrate` with the corrections of 2026-12-27.
  accept: tests with invented items for the field; the real items checked by the ignored tests against the user's own data.
- id: PF-6  status: done   deps: []        desc: `required` and `forbidden` are only enforced for qualities, martial arts, some parts and a few more. Ware, gear, spells, powers, metamagics, enhancements, echoes, forms, mentors and traditions are neither refused nor marked, at creation or in play; limits of echoes neither. `requirements::check` can already judge most of these kinds, but outside tests it is only asked about qualities, what they bring, martial arts and the discount of a Way. Ask it in the shop and in learning.
  accept: a blocked entry of each kind is shown with its reason and refused, unless the game master overrides; all sample files still import; `requirement_coverage` counts these kinds. **0.95.0** (`may_take.rs`; `may_take_oracle` judges all that the sample characters own).
- id: PF-7  status: done   deps: []        desc: SR4 bonuses the data leaves empty, so the app shows too few dice or the wrong price (sr4 rows 1, 5 to 9, 12 to 14, 29): dodge, healing, armor against elements, lifestyle, free contacts, regular income, the qualities of the Samurai ways, one data typo. Needs a place for our own additions to the SR4 data, as `corrections` are for SR6: files in an ignored folder (`vendor/sr4-book/corrections/`) that `make migrate` applies. **Values and names from the books never go in the repository**; its tests use invented entries. SR4 pools for surprise, spells, toxins and disease (SR4A p. 91-93, 197) belong here, as some of these add to them.
  accept: each entry changes its pool, price or contact in a test; the pools are on sheet and in play.
- id: PF-8  status: done   deps: [PF-7]    desc: SR4 adept Ways: a discount only on the powers of that Way, and on one power for every two points of Magic (Way of the Adept p. 13-14). Today any power, any number of times (`magic.rs`, `can_discount`).
  accept: other powers and one too many are refused; characters who have them already open with a warning.
- id: PF-9  status: done   deps: []        desc: Faults of our own: the list of recent campaigns hides errors and can overwrite an unreadable file (`commands/paths.rs`); "add these yourself for now" beside metatype qualities is untrue since 0.63 (`App.tsx`); `make check-sr6-book` reports 18 false differences since it skips `link_infected`; `coverage.md` calls tags unused that other modules read (add "read elsewhere") and counts the fork's SR6 items instead of the books'.
  accept: an unreadable list is reported and kept; the checker ends with 0 failures on unchanged data; each remaining "not used" tag is truly unused.
- id: PF-42 status: blocked deps: [PF-7]    desc: SR5 by the book where Chummer differs (Dale, 2026-12-27): free skills and forms of technomancers by priority (core p. 65), fading of 13 complex forms (p. 252-253), prices and availability of tactical networks (Run & Gun p. 105-106). Data goes in ignored corrections as in PF-7. Look for errata first, and ask Dale if they agree with Chummer. **Waiting for Dale (2026-12-27):** there are errata. A web search quotes those of Run & Gun with the prices and availability that Chummer has, and finds an official forum post on the technomancer rows of p. 65 and a provisional one on fading. The originals could not be opened here (certificate error of the publisher's sites), so none of this is checked at the source.
  accept: new characters follow the book; characters from Chummer and older ones keep what they paid and open without new errors; all sample files still match.

### SR6: Firing Squad and the cities
- id: PF-10 status: done   deps: [PF-9]    desc: Firing Squad as a third book of the extractor (source `FS`), with checks, book selection and the tables that fit kinds we have. Extracted data stays in `vendor/sr6-book/`. List where it changes core rules, and ask Dale if a change isn't plainly meant to replace them.
  accept: `make extract-sr6-book` and `check-sr6-book` pass; every table row is an entry or listed as unread; an SR6 character without the book doesn't see its entries.
- id: PF-11 status: done   deps: [PF-10]   desc: Its qualities, codes for an existing one, quality paths and their qualities, Edge actions and boosts (p. 92-97, 117-120, 129-134). Existing kinds and rules fit.
- id: PF-12 status: done   deps: [PF-10]   desc: Armor, helmets and armor mods (p. 46-55, 157), with what is new: social rating (also for core suits), armor that lowers damage, penalties to movement.
- id: PF-13 status: done   deps: [PF-10]   desc: Weapons, grenades and ammunition (p. 11-45, 152-156), with an attack rating of ammunition that differs by range, and a reminder for weapons with a wild die.
- id: PF-14 status: done   deps: [PF-13]   desc: Weapon modifications (p. 56-68): slots by type of weapon, for core weapons as well; underbarrel weapons; changes to ranges, damage type and settings. **0.100.0.** Plain and hunting rifles, assault cannons, exotic weapons and launchers have no number of slots in the book.
- id: PF-15 status: done   deps: [PF-14]   desc: Accessories (p. 68-74), including those that change the magazine. **0.100.0.**
- id: PF-16 status: done   deps: [PF-10, PF-21] desc: Statuses that Firing Squad adds (p. 106). **0.106.0**, with PF-21.
- id: PF-17 status: done   deps: [PF-11]   desc: Martial arts (p. 96-106): styles and techniques with their prices in karma and nuyen, at creation and in play; Life Path stops saying "not bought"; techniques that make an Edge action cheaper. **0.101.0.** The statuses that some techniques cause stay text until PF-16.
- id: PF-18 status: done   deps: [PF-10]   desc: Tactical networks (p. 89-91): devices, applications and what they give one member. Edge shared by the group needs the hub and stays a reminder. **0.102.0.** Left for the hub: joining a network that someone else in the group owns, and the Edge it holds. Until then each member has the device: give them its price with "Nuyen +" and buy it.
- id: PF-19 status: done   deps: [PF-10]   desc: City chapters of the Hong Kong, Berlin and Seattle printings (from p. 321): qualities first, then gear, street weapons, vehicles and drones. Each city a source of its own, so a group can leave it out. Some qualities bring contacts, languages, availability or monthly costs. **0.103.0:** the three sources and their qualities. **0.104.0:** gear, street weapons, vehicles and drones. Not planned: the reputation modifiers and named contacts of the Seattle chapter.
- id: PF-20 status: done   deps: []        desc: Equipment packs of the Companion (p. 49-71) as SR6 kits. **0.105.0** (`packs.rs`, `things`). Those that consist of modifications from a book without data are listed with what they lack.
  accept: (PF-11 to PF-20) every entry is in the catalogue and in the shop or picker with its price; each effect changes a number or is shown as a reminder, and `sr6_unapplied` stays at 0; tests in the repository use invented entries only.

### Playing
- id: PF-21 status: done   deps: []        desc: SR6 statuses as switches in play (core p. 51-53), with what they do to pools and movement. **0.106.0** (`sr6_traits/statuses.rs`, `Statuses.tsx`). Readings: "actions" (Confused, Zapped) leaves out Defense and everything that resists or heals; toxin resistance and drain aren't Damage Resistance; the shortest movement counts and is halved last. Not done: drugs and weapons that cause a status don't switch it on by themselves, and vehicles, magic and the Matrix only take the dice that always count.
- id: PF-22 status: done   deps: []        desc: What Edge does in SR4 (SR4A p. 61-62, 74-75, 145, 163) and SR5 (core p. 56-57, 197): each use with its cost in play and in the dice roller, and burning Edge. **0.107.0** (`src/dice.ts`, `EdgeCard.tsx`). Readings: dice that sixes bring don't count for a glitch; Edge after the roll counts the glitch anew over all dice; the burned point is one that is left. Limits aren't applied to rolls, so the player does that. PE-4 can use the same rules.
- id: PF-23 status: done   deps: []        desc: SR5 combat and interrupt actions with their cost in Initiative (core p. 163-168, 188-192; Run & Gun p. 119-127). **0.108.0** (`engine/actions.rs`, `src/turn.ts`, `ActionCard.tsx`). Readings: an interrupt needs its whole cost left in this pass; Parry has the Physical limit (core p. 188 and 192), where the data has the weapon's Accuracy; of Parry, Block and Dodge one counts for a defense; a skill that wasn't learned adds nothing to a defense; the four qualities of Run & Gun p. 127 are choices within Full Defense; Reversal is taught by Karmic Response (p. 138). Nothing of a turn is saved. The three Matrix interrupts are paid here too, but their dice aren't added to the Matrix card.
- id: PF-24 status: done   deps: []        desc: Rigging and Matrix (0.109.0): noise, Overwatch Score, marks (SR5 core p. 230-232, 236), dice of Full Matrix Defense (p. 240), consoles with Sharing and slaved drones (p. 267), drone initiative (p. 270, SR4A p. 245), Matrix damage of vehicles, Smartsoft (Rigger 5.0 p. 127), limits of SR4 upgrades (SR4A p. 222). SR4 sensors needed nothing: Improved Sensor Array only lets a bigger package fit (Arsenal p. 138), which is bought by itself. Open: the dice of hot-sim, where core p. 230 (+2) and p. 266 (+1) disagree.
- id: PF-25 status: done   deps: [PF-2]    desc: SR5 Essence Drain and loss of the Infected in play, with Magic following (Run Faster p. 134, 141). Done in 0.110.0: `engine/feeding.rs`, on the play screen. The weeks that powers cost are only a reminder, and a geas is taken by hand.
- id: PF-26 status: done   deps: []        desc: Time in the calendar: training times and limits of downtime in SR5 (core p. 103-107) and SR6 (core p. 68), SR4 learning times (SR4A p. 270), favours with their limits. Done in 0.111.0: `engine/downtime.rs` and `Career::favors`. SR5 has no time for submersion and qualities, SR4 none for attributes. A teacher takes off a quarter by SR5 core p. 105, but a day per hit by p. 141; the app names the quarter.
- id: PF-27 status: done   deps: [PF-7]    desc: Addiction over time: tests due, worse steps, withdrawal (SR5 core p. 414-415). SR4 drugs have no effects in the data at all; enter them as in PF-7.
- id: PF-28 status: done   deps: [PF-7]    desc: Contacts and trade: SR6 Connection raised for karma, nuyen and time (Companion p. 162; the note "no price found" in PC-15 was wrong), heat spreading between factions (p. 190-195), upkeep of groups and asking them for favours, up to Loyalty a month (p. 173-176), buying and selling through a contact with a proposed price in SR5 (core p. 418-419) and SR6 (core p. 244-246). Sample contacts for SR4 (SR4A p. 289-292). Connection, groups and heat are done (**0.113.0**), buying and selling too (**0.114.0**, `src/trade.ts`; the example of Companion p. 194 is dearer than its own text makes it, the text wins). SR4's sample contacts are private data like PF-7, put in by the new `add` of `corrections.rs` (**0.115.0**).
  accept: (PF-21 to PF-28) each rule has a test with the page it comes from, works in play, can be undone like other events, and never blocks a group that ignores it.

### Smaller
Arsenal, Augmentation, Runner's Companion and Unwired are there in a later printing too; where the printings differ the later one counts. The private corrections were compared with them: no difference.

- id: PF-29 status: done   deps: []        desc: Magic: custom traditions choose their spirits; SR5 quickened spells and preparations; ally spirits with their karma (Street Magic p. 103-104, Street Grimoire p. 200-207); SR4 limit on metamagics (Street Magic p. 52); spells and traditions to choose on powers and reagents. Dropped after a look at the pages: the price of weapon foci in SR4 karma creation (the second printing of Runner's Companion, p. 43, has the price of play, which the app uses) and a spell as the free lesson of a grade (in none of the books). **0.115.0** (`quickening.rs`, `allies.rs`, `src/preparations.ts`). Readings: karma for quickening is paid only at that moment; the hours of a preparation are counted by hand; an ally's services, loyalty and tests stay with the players.
  accept: each has a test with its page; `coverage.md` no longer calls `selecttradition` and `selectspell` unused.
- id: PF-30 status: done   deps: []        desc: SR6 texts that do something but have neither effect nor reminder: most spells and critter powers, lifestyle qualities and components. `sr6_unapplied` skips these kinds. **0.116.0** (`cast` in the data of spells, `play` in that of homes). Needs the corrections of 2026-12-27 and `make migrate`. Spells are reminders: they don't change the sheet of whoever they are cast on.
  accept: `sr6_unapplied` covers them and stays at 0.
- id: PF-31 status: done   deps: [PF-7]    desc: SR4 items of smaller books, about 30, and three price or ammunition faults in the core data (sr4 rows 25 to 28), by the same way as PF-7. **0.117.0**. Most of row 25 was there under other names. Needs the corrections of 2026-12-27 and `make migrate`. Left out: a military nexus (its price depends on two numbers, and the data has no parts to build a nexus from), magical groups (no place for them), one drug table in SR3 rules.
  accept: they can be bought at their printed price; nothing of them is in the repository.
- id: PF-32 status: done   deps: []        desc: Editing: notes on qualities, spells and powers seen, written and exported; hand-made bonuses that bring qualities or powers; plugins during creation and more proposals of plugins; Chummer round trip of sustained spells, Matrix damage, contact colours and the grants of life modules; trying spells, lifestyles and critters on a character in the editor. **0.118.0**: the notes and the Chummer round trip. Chummer has no field for what a life module gave, so it stands in the file in one of our own, which Chummer skips and drops when it saves. Critters' powers that are kept up stay in the file, but play doesn't show them. The editor's trial of spells, lifestyles and critters is in the same release. **0.119.0**: hand-made bonuses, and what plugins can propose in play (`propose.rs`: they only name an entry). **0.120.0**: plugins during creation (`plugins/drafted.rs`, `commands/plugins/creation.rs`), for those that want `during_creation`. They can't raise attributes or skills there, take qualities that change attributes or awaken somebody, or keep data.
  accept: a test for each; the round trips lose none of these.
- id: PF-33 status: done   deps: []        desc: CI and documents: run `make test-sr6-book` (needs no PDFs) and `make test-plugins`; build `crates/core` for WASM, which CLAUDE.md demands and nothing checks; browser scenarios if a runner can. README, `docs/index.md`, CLAUDE.md and CONTRIBUTING.md still speak of two editions, four crates and 153 tests. Done 2026-12-27, tried in a clean copy of the repository and each check broken on purpose. The browser scenarios run on Chummer's public data (`tools/chummer_data.sh`, `make test-browser`); the 46 that need the books are named in `apps/desktop/e2e/books.mjs`. Not seen on GitHub yet: `ci.yml` only runs for `main` and pull requests.
  accept: each check runs in `ci.yml` and fails when broken on purpose; no document names a count that goes stale.
- id: PF-34 status: done   deps: []        desc: Small leftovers of the plan. SR4: initiative cap of critters, options of A.I. programs, 13 weapons without ranges, Edge maximum of drakes. SR5: cities and districts of lifestyles, off hand (`ambidextrous`), `essencemax`, old characters whose armor still counts by half. SR6: sprites as characters, options of two drones (core p. 299). All: cyberzombies at creation, portrait and details of a possessed body, a dragon's skills above 6 in play (check first). **0.121.0**: the initiative cap (printed for metatypes too, so all have it; saved characters without it stay without), the Edge of drakes, ranges, `essencemax`, the off hand, old armor (SR4 had the same mistake), the looks of a possessed body, and the drone options as private data. Nothing to build for the rest: SR4 A.I.s can't add options, their inherent programs have two fixed ones "but may not have any other" (Runner's Companion p. 89), and programs they buy are gear, which takes options already; no starting character can be a cyberzombie (Augmentation p. 155), so the change in play is enough; no book gives dragons a maximum of skills, so a skill ends at what it starts with (`a_critter_keeps_a_skill_above_the_usual_maximum`). Without ranges on purpose: one implant of which only the farthest distance is printed, one that throws with a Strength but names no table, one non-lethal weapon, and what is fired from orbit. The off hand counts for attacks, not for SR4 parrying; in SR6 it is about Edge and stays a note; a possessed body has no reputation, since it is the vessel's. **0.122.0**: cities and districts (names only, no book gives them a price; Chummer keeps the rating but uses it nowhere), and SR6 sprites, whose "Make its sheet" button could only fail before. A sprite has no cold sim, hot sim or Edge of its own: only the initiative that is printed.
  accept: a test for each, or a line here why not.
- id: PF-35 status: done   deps: []        desc: Small rules no list had. SR4: a lifestyle bought for good and its limits by SIN, hotels (Runner's Companion p. 158-160), programs that age (Unwired p. 109), overmodification (Arsenal p. 129). SR5: Street Cred on the Social limit (core p. 368), reputation by faction (Cutting Aces p. 156-159), social maneuvers (p. 153-155). SR6: healing as an action (core p. 119-121), dice for several attacks, off hand and grapple (p. 47-48, 110-111), wild die in the dice roller (p. 48); how far critters get on foot, which play shows as a character's 10 and 15 m though their entries say otherwise. **SR6 and Street Cred done in 0.123.0** (`sr6_traits/pace.rs`, `sr6_gear/close.rs`, `dice.ts`): a wild die replaces one of the dice (p. 48, 117), part of a point of Essence makes first aid a hit harder, and drain, supplies and "once for the same injuries" are only written beside it. **SR5 social and SR4 done in 0.124.0**; an SR4 program's age needs weeks in the calendar, and overmodification is a house rule, off by default.
  accept: a test with its page for each.

### Decided by Dale on 2026-12-27
SR6 optional rules, SR4 by priorities, tools for the game master and the wishes in `notes.md` are in scope. Where our SR5
printing and Chummer's data differ, **the book wins** (PF-42, above).

- id: PF-40 status: done   deps: []        desc: SR6 house rules, part 1: switches saved with the character like those of SR4 and SR5 (`docs/parity/house-rules.md`), all off at first; then the optional rules of creation and advancement (Companion p. 146-155). **0.125.0**: the switches, and the rules in the table at the end of `docs/parity/house-rules.md`. **0.126.0**: transhumanism, burning out and latent awakening (p. 146), which depend on the order of events.
  accept: every switch is off for old and new characters and changes nothing then; each has a test on and off; changing one in play is an event and what was paid stays paid.
- id: PF-46 status: done   deps: [PF-40, PF-10] desc: SR6 house rules, part 2: those that change numbers on the sheet, healing by lifestyle among them (Companion p. 145-153), those about Edge (p. 143-144) with their actions (p. 144, 157), and the optional rules of Firing Squad. Also the aspected magicians with more and faster preparations (p. 148), and addiction tests (p. 154). **0.127.0**: the numbers on the sheet and healing. Firing Squad has no optional rules (searched twice), only a weapon class it calls optional. **0.128.0**: Edge. **0.129.0**: bleeding, the count until death, aspected magicians and addiction tests. Faster preparations are left to the table.
  accept: as PF-40.
- id: PF-41 status: done   deps: [PF-7]    desc: SR4 by priorities (Runner's Companion p. 38-41), beside build points and Karma. The table is read from the user's own book or entered in the ignored additions of PF-7. **0.130.0**; needs `priority.json` in the corrections and `make migrate` (`docs/sr4-priorities.md`, with what the pages leave open).
  accept: a character of each kind of talent can be made, saved, reopened and advanced; each priority is used once; without the table the method isn't offered and the app says why; tests use an invented table.
- id: PF-43 status: done   deps: []        desc: Game master, part 1: a screen of its own for a campaign, with the group's characters side by side, initiative for everybody, and opponents that can be damaged and removed. Decide first what it reads: characters of the campaign file, and copies from the hub as they are, read-only. **0.131.0** (`docs/game-master.md`).
  accept: a fight of a group and opponents can be run in each edition; nothing in a player's character changes unless the game master owns that file.
- id: PF-47 status: done   deps: [PF-43, PF-10] desc: Game master, part 2: opponents from the books: grunts and prime runners of each edition with professional rating, SR6 stat blocks of Firing Squad (p. 135-150), and own ones saved for later. **0.132.0**; `docs/game-master.md`. SR4A p. 281-284, SR5 p. 381-384, SR6 core p. 204-210; not those of adventures. Prime runners are characters on the other side, as the books only have rules to build them.
  accept: an opponent can be picked, changed, copied and put in a fight; those of the books stay out of the repository.
- id: PF-48 status: done   deps: [PF-43]   desc: Game master, part 3: surroundings that change everybody's dice: light, weather, noise, background count, hostile places; barriers. **0.133.0**; `docs/game-master.md`. Hostile places and zones are modifiers typed by the game master; barriers are reminders with a monitor.
  accept: what is set shows as a modifier in the pools it changes, with its page, and goes when it is taken away.
- id: PF-49 status: done   deps: [PF-43]   desc: Game master, part 4: chases, hosts with their IC, and small-unit tactics (Run & Gun; Firing Squad p. 86-89). **0.134.0** (hosts), **0.135.0** (maneuvers, chases); `docs/game-master.md`. SR4 has no rules for maneuvers and SR6 none for chases.
  accept: one of each can be run from start to end in the editions that have rules for it.
- id: PF-45 status: done   deps: []        desc: Descriptions of all items when building and playing, read from the user's own PDFs into an ignored folder on their machine, like SR6 data. Never in the repository, a release or on the hub.
  accept: with the PDFs, an item shows its text and page, and what wasn't found is listed; without them only book and page; a test makes sure that a hub upload and an export hold none of it.
  note: 0.136.0. The spirit powers of Street Grimoire, contacts of SR6, components of SR6 homes and a few options have texts but no button yet.
- id: PF-50 status: done   deps: []        desc: Export to FoundryVTT and Roll20, and import where the format allows it. Look up first which system and sheet each edition has there, their present formats and licences; write it down in `docs/parity/`. (SR5 done in 0.137.0, SR6 for the Roll20 sheets in 0.138.0 and for FoundryVTT in 0.139.0; SR4 for FoundryVTT in 0.140.0; why nothing is imported from there: `docs/parity/virtual-tabletops.md`)
  accept: a character of each edition with a usable target opens there with its attributes, skills, gear and pools; what is lost is listed at export.
- id: PF-51 status: done   deps: [PF-2]    desc: Essence of the Infected that goes up and down in play (Run Faster p. 141; SR4 Runner's Companion p. 77): the most Magic follows it, points out of reach come back for karma, a geas or drained Essence, and drained Essence can lift Magic for a while. **0.141.0**: SR5 was done in 0.110.0 (`engine/feeding.rs`); this adds SR4, what nosferatu and mutaqua can hold, and the limit on raising Magic. An implant takes from Essence and from its maximum, as before; SR4 takes the Essence for a boost when the boost ends.
  accept: losing and regaining a point of Essence moves Magic as the page says, each way back has its price, and what augmentations cost stays lost.
- id: PF-52 status: done   deps: [PF-3]    desc: SR5 talents of Forbidden Arcana at priorities B to D (Apprentice, Enchanter, Explorer, Aware): in the data and read from files, but not offered in the builder. **0.142.0**; the book isn't among our PDFs, so this follows the game data.
  accept: each can be picked where its priority allows, with its Magic and what is free, and learns only what it may.
- id: PF-53 status: done   deps: [PF-4]    desc: SR5 shapeshifters in play: choose the form they are in, so that dice pools, condition monitors and wound modifiers follow it; bite and goring horns only as the animal (Run Faster p. 102). **0.143.0** (`two_forms.rs`, `Condition.animal`, `inForm`); worn things and implants aren't taken off when it shifts (p. 123), a line says so.
  accept: changing form changes the pools and monitors shown; damage taken stays; the natural weapons come and go.
- id: PF-54 status: done   deps: [PF-6]    desc: SR5 magical arts: entering an art brings one of its rituals, enchantments or metamagics along (Street Grimoire p. 139). Today the art takes the lesson of the grade, and the first metamagic costs karma or another grade. Metamagics of the core rulebook need no art (core p. 325-326). **0.144.0** (`engine/arts.rs`).
  accept: a grade spent on an art gives one more lesson, which must belong to that art; a second one costs as before; imported characters keep what they paid.
- id: PF-55 status: done   deps: [PF-7]    desc: What PF-7 left as words. SR4: the discount and the running and cover rules of one Samurai way, and fear or Intimidation of another (Way of the Samurai p. 10); the other spirit pacts (Street Magic p. 108-109); immunity to one toxin or disease (SR4A p. 92) and sealed armor (p. 327); feywear with a quality (Attitude p. 157). SR5: qualities with a regular income only have a text in the data, though `income` works there too. **0.145.0** (`crates/core/tests/look_up.rs`; the values are in the private corrections).
  accept: each one changes a number or has a line that says to look it up; tests use invented entries.
- id: PF-56 status: done   deps: []        desc: The hub test `the_app_can_end_at_every_moment` can fail under load: it depends on chance whether it ends the app between writing and sending. Seen once on 2026-12-27; alone it passed 4 of 4. It also failed CI on main on 2026-12-28, together with the plugin test `cheap_steps_do_not_take_long`, where a module took 3.6 s of the 3 s allowed.
  accept: the moment is brought about on purpose, and the test passes 20 times in a row beside a full build; the plugin test still finds a step that is too cheap, but not a slow machine.
- id: PF-57 status: done   deps: [PF-27]   desc: Overdoses: damage from taking a drug while on it, or on one with a shared effect, in SR5 (core p. 415), and the guideline of SR4A p. 257; tolerance from Arsenal p. 73 (optional there). **0.146.0** (`crates/core/tests/overdose.rs`; tolerance is only a line).
  accept: each rule has a test with its page, only gives notes or proposes damage, and can be undone.
- id: PF-58 status: blocked deps: [PF-50]  desc: Take what a session changed back from an actor that FoundryVTT saved: damage, Edge spent, nuyen and karma, shown side by side and entered only when confirmed. Waits for Dale: is it worth having?
  accept: a saved actor of each of the three systems proposes the differences; confirmed ones are entries of the ledger; a file of someone else is refused.

- id: PF-59 status: done   deps: [PF-45]  desc: **0.150.0.** Left: the texts behind the **i** still come from `make extract-texts`; rules without an **i** are found through the list of books and the search; tried in a real window on Linux only. The user chooses a folder with their own book PDFs in the app, and can open the PDF at the page of a rule, weapon, spell and so on. Asked for by Dale on 2026-12-29, "at some point". Builds on PF-45 (the **i** beside a name shows book, page and text), which finds PDFs by their titles, but only in `vendor/` and through `make extract-texts`. Decided by Dale on 2026-12-29: the PDF opens in a viewer inside the app. The printed page comes from the page labels of the PDF, or else from the numbers in the margins.
  accept: the folder is remembered on this computer only; each book found or missing is listed and can be put right by hand; the **i** opens the right page of a book of each edition; without PDFs all is as now; a hub upload, an export and a player package hold neither the PDFs nor their folder.
- id: PF-44 status: dropped deps: []       desc: The web version, phase 2 of the first plan. Dale, 2026-12-27: not wanted; the hub does what phones need from a server.

**Left out, with the reason:** `essencemodifierpostexpression` (Chummer never uses it; reported on import); Chummer's XSL sheets
(own sheets instead); prices of home-made drugs (on purpose); SR6 tools and sensors without a number (the books give none);
unexplained numbers of printed SR6 characters (marked in `expected/characters.json`); optional nanoware rules of SR4
(Augmentation p. 22-23; ask if wanted). **Needs a person, not the driver:** trying sheets, PDF and hub on Windows and macOS,
where the page process has no memory limit; native speakers for the translations.

**Could not be checked:** about 60 SR5 books that are in the catalogue but not here as PDF, and SR6 supplements beyond the
three above; most stats of SR5 weapons, vehicles and critters (a sample of prices and all spell drains matched); SR6 spells,
gear, vehicles and Companion qualities entry by entry; SR4 data printed as prose or in pictures.

## PE — Phones and tablets (plan: `docs/mobile-plan.md`)
- id: PE-1  status: todo   deps: [PD-4] desc: Trial on Android: one character on a real phone. The six questions in `docs/mobile-plan.md` were decided on 2026-12-27. Needs Dale's phone for the trial.
- id: PE-2  status: todo   deps: [PE-1] desc: Files on phones: copy in, export, open from other apps, own folder, game data.
- id: PE-3  status: todo   deps: [PE-2] desc: Reading characters of all three editions on a phone and tablet.
- id: PE-4  status: todo   deps: [PE-3] desc: Tracking play: damage, Edge, ammunition, karma, nuyen.
- id: PE-5  status: todo   deps: [PE-4] desc: Handing a character over between devices.
- id: PE-6  status: parked deps: [PE-5] desc: iOS. Needs a Mac and Apple's paid developer programme; Dale has neither Mac nor iPhone or iPad (2026-12-27). A page from the hub is the other way, see `docs/mobile-plan.md`.
- id: PE-7  status: todo   deps: [PE-5] desc: Hub on phones.
- id: PE-8  status: todo   deps: [PE-5] desc: Release: CI, signing, guide; stores only if decided.
