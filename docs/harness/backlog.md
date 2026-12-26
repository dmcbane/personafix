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

---

# Chummer parity (4e / 5e / 6e) — started 2026-12-25

Ground rules for every item and every agent brief:
- **Licensing:** Chummer is GPL-3, personafix is MIT/Apache. Learn behaviour, formulas and file
  formats from the source; write original code. Never translate the C#. Never commit vendor data.
- **6e:** data comes from Dale's own books, as PDFs in `vendor/` (core rulebook, Hong Kong printing, and
  the Sixth World Companion). The book wins over `vendor/chummer6e`, which only cross-checks. This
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
- id: PA-5  status: todo   deps: [PA-2, PA-3]  desc: Structured effects from `<bonus>`, resolved from every owned item, plus generated coverage report with ratchet. **Status (0.53.0):** engine, stacking, limits and limbs done; see `docs/parity/coverage.md` for tags still unsupported. On sheets since 0.59.0; skills, limits and attribute tests since 0.62.0.
- id: PA-6  status: done   deps: [PA-2]        desc: Data-driven metatypes and metavariants (importer currently drops metavariant silently). **0.54.0.** Granting racial qualities waits for PA-8.
- id: PA-7  status: done   deps: [PA-2]        desc: Build method field: BP, Karma, Priority, Sum-to-Ten, Life Modules. SR5 special points and starting Magic done in 0.55.1; Sum-to-Ten and priority arrays done in 0.56.0. SR4 build points and Karma complete in 0.57.0. SR5 karma ledger and Karma builds done in 0.58.0 (all 27 saved balances and 34 Essence totals match; the samples include no Karma build, so that method is only unit-tested). Life Modules done in 0.61.0 (not exported to Chummer yet).
- id: PA-8  status: todo   deps: [PA-5]        desc: Nested owned items and generic acquire/modify/remove ledger events. **0.59.0**: item trees, prices, effects on sheets, import and builder done; attributes match every save, and money matches 133 SR4 and 27 SR5 characters. Ledger events, shopping in play and opening balances done in 0.60.0. Capacity done in 0.64.0. Left: accessory mounts (PC-5) and vehicle slots and weapon mounts (PC-8); bonding foci (and its karma); custom drugs; schooling cost.
- id: PA-9  status: done   deps: []            desc: Split `commands.rs`, `characterStore.ts`, `SavedCharacterView.tsx` by area. Left over: `commands/paths.rs` ignores errors in the recent-campaigns file and can overwrite an unreadable one.

## PB — Oracle
- id: PB-1  status: todo   deps: [PA-5, PA-6]  desc: All `.chum5` samples: computed attributes equal Chummer `<totalvalue>`.
- id: PB-2  status: done   deps: [PA-5, PA-6]  desc: SR4 `.chum` import, checked the same way against the bundled NPC saves. **0.57.0**: all 398 saves import; 14 of 16 archetypes total 400 BP, the other 2 predate the Uncouth cost. Items inside items, foci, spirits, martial arts, initiation and lifestyles are listed in the notes, not imported (PA-8 and later).

## PC — Feature areas (template slice first, then parallel agents)
- id: PC-1  status: done   deps: [PA-5, PA-8, PA-9]  desc: TEMPLATE — qualities end to end. **0.63.x**: granted and racial ones (checked against the saves), repeats, pick lists, changes in play.
- id: PC-2  status: done   deps: [PC-1]  desc: Creation methods for each edition. See PA-7; SR6 is PC-15.
- id: PC-3  status: done   deps: [PC-1]  desc: Skills, groups, knowledge skills, specialisations, martial arts. **0.68.0.** Left: `reflexrecorderoptimization`, SR5 critter `uneducated`, a warning before an SR4 group breaks.
- id: PC-4  status: done   deps: [PC-1]  desc: Gear with nesting, commlinks/cyberdecks, programs, drugs. **0.70.0.** Left: `addware`, `addgear`, `disablequality`, Greyware and Magic, critter powers from drugs, bonuses of gear in the Chummer export.
- id: PC-5  status: done   deps: [PC-1]  desc: Weapons with accessories, ammo, recoil and range. **0.66.0.** Left: special modification limit. Paired and vehicle weapons done in 0.70.0.
- id: PC-6  status: done   deps: [PC-1]  desc: Armor and armor mods.
- id: PC-7  status: done   deps: [PC-1]  desc: Cyberware/bioware grades, capacity, suites, limbs. **0.70.0.** Left: `addware`, `addgear`, `disablequality`, Greyware and Magic, critter powers from drugs, bonuses of gear in the Chummer export.
- id: PC-8  status: done   deps: [PC-1]  desc: Vehicles, drones, mods, weapon mounts. **0.65.0.** Left: rating changes in play, drone initiative, Matrix damage, Smartsoft, SR4 sensor upgrade and commlink limits. The shop lists same-named mods once, hiding the second Chameleon Coating.
- id: PC-9  status: done   deps: [PC-1]  desc: Magic: traditions, mentors, spirits, foci, rituals, initiation, metamagic, powers. **0.67.0.** Left: `unlockskills` (talent qualities say it is not applied), `limitspellcategory`, `allowspellcategory`, `allowspellrange`, `blockspelldescriptor`, `metamagiclimit`, `burnoutsway`, `essencepenaltymagonlyt100`, `freespiritpowerpoints`; custom traditions; a spell as a free lesson; SR5 power points bought in play.
- id: PC-10 status: done   deps: [PC-1]  desc: Resonance: streams, sprites, complex forms, submersion, echoes, paragons. **0.69.0.** Left: options of SR4 forms, limits of echoes, a price check for echoes and metamagics learned without a grade, SR5 schooling for submersion, a Matrix damage track.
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
- id: PC-21 status: done   deps: [PC-15, PC-18, PC-19, PC-20] desc: What SR6 still lacked. **0.82.0.** Left: martial arts, whose rules are in Firing Squad and not in our books; racial powers of metasapients (PC-12); a better suit for the dog drone (core p. 299); tools, cameras and sensor functions have a description but no number in the app.
- id: PC-22 status: dropped deps: [] desc: Chummer files for SR6. No Chummer has them: the Chummer6e fork writes `SR5` into every save, and apart from about 70 entries its data and rules are SR5's. SR6 characters move as JSON (tested in `commands/sr6.rs`).
- id: PC-16 status: done   deps: [PA-2]  desc: Read the SR6 books into the catalogue: PDF to `vendor/sr6-book/*.json`, and from there with `make migrate`. **0.71.0.** Left: equipment packs of the Companion, weaknesses of critters.

## PD — Platform (last)
- id: PD-1  status: done   deps: [PC-13] desc: Data editor. **0.87.0.** Left: notes on qualities, spells and powers can not be seen or edited; bonuses by hand that bring qualities or powers; trying spells, lifestyles and critters on a character.
- id: PD-2  status: done   deps: [PC-14] desc: Translations. **0.89.0:** foundation, names and part of German. **0.90.0:** all of German. **0.91.0:** fr, ja, pt-BR, zh-CN. No native speaker has read them.
- id: PD-3  status: done   deps: [PC-14] desc: Plugin system. **0.86.0.** Left: proposals for gear, qualities, spells, damage and new skills; plugins during creation; `make test-plugins` in CI.
- id: PD-4  status: done   deps: [PC-14] desc: Online character hub: a server for each group, invitations, no accounts, private by default (`docs/hub.md`). **0.92.0.** Left: tried on Linux only; the second process that lays out pages has no memory limit on macOS.

## PE — Phones and tablets (plan: `docs/mobile-plan.md`)
- id: PE-1  status: todo   deps: [PD-4] desc: Trial on Android: one character on a real phone. HUMAN CHECKPOINT first: discuss the six questions in `docs/mobile-plan.md` with Dale; nothing starts before that.
- id: PE-2  status: todo   deps: [PE-1] desc: Files on phones: copy in, export, open from other apps, own folder, game data.
- id: PE-3  status: todo   deps: [PE-2] desc: Reading characters of all three editions on a phone and tablet.
- id: PE-4  status: todo   deps: [PE-3] desc: Tracking play: damage, Edge, ammunition, karma, nuyen.
- id: PE-5  status: todo   deps: [PE-4] desc: Handing a character over between devices.
- id: PE-6  status: todo   deps: [PE-5] desc: iOS. Needs a Mac and Apple's paid developer programme.
- id: PE-7  status: todo   deps: [PE-5] desc: Hub on phones.
- id: PE-8  status: todo   deps: [PE-5] desc: Release: CI, signing, guide; stores only if decided.
