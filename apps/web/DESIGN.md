---
name: Cogore
description: A study system for language models and the systems around them, with a game about live systems. Black and white, large clear type, boards and labs as the pictures, heat as the only strong color. Every number has a visible source.
---
# Design System: Cogore

This file records what the build has. Follow it for each change of the interface.

## Idea

Each screen has one obvious next action, and every number on it has a visible source. Text is large and plain. The pictures are working things: a board that runs, a lab that you can break, a path that you populate. Boards show cause and effect with motion: request flow, load, heat. Panels float over a board as glass.

A page has two ink tones (`--silk`, `--silk-muted`), space in place of lines, and soft fills in place of borders. No eyebrow labels, section numbers, breadcrumbs, dividers, bordered cards, badges or italics.

## Color roles

Black and white. Grays carry structure. Color carries state only, always with a glyph. Tokens live in `packages/ui/src/tokens.css` and `packages/ui/src/themes`. Feature CSS uses tokens only, never hex. House themes: Night (id `oxblood`, dark) and Day (id `white-mask`, light). The old token names stay; their meaning is monochrome.

| Role | Token | Night | Day |
|---|---|---|---|
| Ground | `--mask`, `--mask-raised`, `--mask-sunken` | near black, `#111`, black | near white, white, `#f0f0f0` |
| Ink | `--silk`, `--silk-muted` | white, gray | black, gray |
| Lines | `--copper` (idle), `--copper-hot` (busy, focus ring) | gray, white | gray, black |
| Parts | `--chip`, `--chip-ink` | dark body, light text | white body, dark text |
| Traffic | `--signal` | white particles | black particles |
| State | `--ok`, `--warn`, `--hot`, `--fail` | emerald, amber, red, gray | darker set |
| Action | `--primary`, `--primary-foreground` | white button, black text | black button, white text |
| Glass | `--glass`, `--glass-strong`, `--glass-border` | floating panels, header, sheets | |
| Depth | `--shadow-1..3`, `--shadow-card`, `--glow` | cards, panels | |
| Ground marks | `--grid-dot`, `--hairline` | dot grid, rules | |
| Reward | `--reward`, `--reward-ink`, `--on-reward` | gold: only for what the learner earned (points, streak, stars, chest, medal, a beaten par) | |

## Type

Geist (variable) for UI, body and display; Geist Mono for numbers in goals, meters, bills and results. Display weight 650, letter spacing 0. Study text is 17 px, lesson text 19 px at 1.68. No text on a page is smaller than 14 px. Trace stays only as the board silkscreen face. Math is MathML in STIX Two Math (`features/study/math.css`, a subset, loaded only by pages with a formula).

## Shape

Radius tokens: `--radius-s` 8 px (chips, fields), `--radius-m` 12 px (buttons), `--radius-l` 18 px (cards, panels), `--radius-xl` 28 px (sheets, hero cards). No chamfers. Board parts are rounded boxes with a 1 px outline.

## Shared classes

`.btn` with `.btn-primary`, `.btn-secondary`, `.btn-text`, `.btn-lg`: a flat face on a 3 px lower edge, and a press moves the face onto the edge. Answers, stones and cards that you press have the same edge. `.select` draws one chevron on each select menu; `.glass`; `.card`, `.card-link`; `.mono`; `.tabular`; `.rise` (scroll entrance, only with motion allowed, visible by default).

## Context on the board

- Clients show their send rate (`2,000 req/s`). Services and databases show live rate against capacity (`1,900 / 1,000 reads/s`), caches show hit share. Idle parts show their size.
- A load bar under each part: gray, `--warn` from 80 percent, `--hot` from 100 percent, with a triangle and the percent.
- Links: gray lines, brighter when busy, a pill with protocol and live rate (`SQL · 2,000/s`). Particle density follows the rate. Errors fall off in `--hot`.
- Host zones: spec on the left (`VPS · 2 vCPU · 8 GB`), price pill on the right (`16 USD/mo`).
- Capacity comes from one helper, `partCapacity` in `packages/board/src/model/capacity.ts`; the board and the mission card both use it.

## Surfaces

- Home (`pages/index.astro`, `features/landing`): the headline, one sentence, "Start with pretraining" (filled) and "Find my level". Beside it, Jay stands in the corner of a loss curve and speaks what the model writes (`features/train/HomeTrain.astro`). At rest it plays a recording of a real run (`replay.ts`, frames in `example.json`): the curve draws itself, noise turns into words. One button trains the model on the device. Then the eight stages of a model's life (`Stages.astro`): the same token blocks go through eight large pictures (`stage-art/`), and from 1000 px each picture stays in the middle while its text scrolls past. Then the run game with a live cluster, one real lab, all paths as keys with their emblems, one real question (`TryOne.astro`) beside the memory curve that draws itself once, the board game (`HeroBoard`) and the questions. All sections have one gap and stand on 12 columns. A learner who comes back sees the path, what is left, the next step and the reviews of today in the hero.
- Paths (`features/study/path`): the list leads with one path in a large composition. The others stand in a grid of four columns in which start and end line up. Courses follow, smaller. Each path and course has an emblem (`Emblem.astro`) that plays its idea once when you point at it or focus it (`emblem.css`), and once on the screen of a phone. A path page is a trail: stones with the emblem of each course on one thick line, lit up to the present step, with a small light that moves to the next one. The stones sway, the text has one left edge. Only the next step is large and has the filled button. A step shows its state by shape: ring (next), lit with a check (done), hollow (proved), dark (later). The head stays beside the trail on wide screens, and each part of its meter answers to its step. A course page has the same trail with lessons, drills, workshops and a chest at the end of each module. An optional entry test links to lessons outside the path. These lessons do not add steps to the trail.
- Practice (`features/practice`): one question on each screen, a bar that fills, the answer and the reason at once from the bottom edge. A miss comes back later in the same session. The end shows Jay, the points and one next action.
- Training game (`features/train`), run game (`features/run`), daily estimate (`features/estimate`): the picture and the one main button fit the first phone screen. Other settings wait behind "More settings". The result has the score, one reason, one suggestion and sharing.
- Game layer (`features/game`): the chip in the header shows the streak and the goal of today. Its panel has the week, the quests, the chest and the medals. Quiet mode hides every part with the class `game-part`.
- Lesson (`features/study/lesson`): one text column of 43 rem. Labs, code and the quiz hang out by one gutter, so their content stands on the line of the text. From 1360 px a rail at the left fills with the place in the lesson, below that a thin line runs at the edge of the header. Code has a highlight in weight and tone, and its output is part of the same object. What is too wide scrolls and fades at the edge that has more. The steps of the worked problem open one after another in one connected column. The quiz shows one question at a time with the verdict and the reason, and the next key stands where "Check" was. The cards are a stack that turns. With JavaScript off all questions and cards show. The page ends with the stone of this lesson and one filled button to the next step.
- Lesson graphics (`features/explain`): one SVG for one section, with the numbers of its text. All motion runs on one clock, so the learner can pause it and drag it back and forth. With reduced motion it opens on the result. `explain.ts` has the rules, and a test checks them.
- Lesson index: find by word, depth and state. One row for each lesson: state, title, summary, time. The filter is in the address.
- Labs (`features/study/lab`): a gallery with a picture of each lab by track (one open track at a time on a phone). Each lab states its goal, marks it with a check when the learner gets there, keeps its settings in the address and can be shared or embedded. Pictures come from `tools/lab-images.mjs`. A test fails when one is old. The lamp exercise shows the tone time and the clock error even with sound off.
- Play (`features/play`): glass top bar; mission card with the situation (traffic, limit, bill from `situation-data.ts`) and goal chips with a meaning line; coach card on tutorial levels with a cause line and a ghost card; dock part cards with what the part does and what it costs; Tune inspector with only the level's knobs (`Knob.tsx`); report as side panel (desktop) or half sheet (phone) with bill, timeline and a short white burst on a win.
- Answer levels (`features/play/puzzles`): Order cards on a numbered rail with a glyph per step and a pointer drag that reorders only on drop; after Check, a log time scale. Estimate: brief numbers as chips, number field, log ruler, worked terms and tolerance bands. Choose: option cards with a board diagram each and an outcome after Check.
- Map (`features/map`): Continue card, progress stats, chapters as a path of nodes with type glyphs; state by shape (filled and check, ring and pulse, dashed and lock). Depth worlds below, grouped by the chapter that opens them.
- Read, list and settings pages: editorial column, tables with thin rules, cards on `--mask-raised`.
- Blog (`features/blog`, posts in `src/content/blog/{slug}.md`): post cards with a mono date line; the post is the read column with a mono meta line (date, update, reading time), plain tag labels, an optional 1200 by 630 image, monochrome code, scrolling tables, footnotes under a hairline, open questions, one call to play and three more posts.
- Code practice (`features/code`, problems in `packages/content/code/{slug}.json`): the list is one hairline table (title, difficulty as 3 ink pads and a word, minutes, local read state, Start), a block per row on phones. The problem page is the read column with a contents rail: story, requirements, stages with checks, hints in closed `details`, a self-review of real check boxes, the write-up and board levels as cards. Practice is one column, one step at a time ("Step 2 of 5" over the step title): selects, numbered steps, a consent box, commands in sunken mono wells with Copy, one status line, then a verdict with a state glyph, a rubric table with 4 pads per score and dash lists. With JavaScript off it shows one line and the self-review.
- Share cards (`crates/render`): the same monochrome palette, rounded panel.

The interview list links to a second problem seven days after the first scored round. A repeat round does not delay this check. The learner can read the answer after opening the comparison.

## Sound

Short synthesized sounds (`lib/sound.ts`, no files) for answers, builds, runs and wins, called by `feedback(name)`. A row of right answers climbs a scale. Sound starts only after a tap, is on by default and has a switch on each exercise and in the settings. Every sound has a visible twin.

## Motion

Jay has a wide neck gap and a larger eye at 16 px. The header bird hops once on focus or hover. The page companion uses gold on the lower wing only for a win or a streak.

Durations and easing in tokens (`--dur-*`, `--ease-*`, `--ease-spring`). Reduced motion (OS or in-app) sets durations to 0, stops loops, the 3D board and the particles, and shows end states. Loops pause off screen and in a hidden tab. Content never waits on motion.
